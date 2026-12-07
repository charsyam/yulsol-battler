use crate::{
    App,
    auth::{self, RecentRoom, same_origin, uncached},
    game::{BestRecord, Character, MAX_PLAYERS, RoomMode, ScenarioId, World},
    normalized_name, records,
};
use axum::{
    Json,
    extract::{State, ws::Utf8Bytes},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::watch;

pub const MAX_ROOMS: usize = 32;
const ROOM_RESERVATION: Duration = Duration::from_secs(120);

pub struct Room {
    pub title: String,
    pub mode: RoomMode,
    pub scenario: Option<ScenarioId>,
    pub battle: Option<Battle>,
    reservation: Option<(u64, Instant)>,
}

impl Room {
    pub fn new(title: String) -> Self {
        Self::with_mode(title, RoomMode::Survival, None)
    }

    fn with_mode(title: String, mode: RoomMode, scenario: Option<ScenarioId>) -> Self {
        Self {
            title,
            mode,
            scenario: (mode == RoomMode::Scenario).then(|| scenario.unwrap_or_default()),
            battle: None,
            reservation: None,
        }
    }

    fn reserved(title: String, mode: RoomMode, scenario: Option<ScenarioId>, owner: u64) -> Self {
        Self {
            reservation: Some((owner, Instant::now() + ROOM_RESERVATION)),
            ..Self::with_mode(title, mode, scenario)
        }
    }

    pub fn player_count(&self) -> usize {
        self.battle
            .as_ref()
            .map_or(0, |battle| battle.world.count())
    }

    pub fn battle(&mut self) -> &mut Battle {
        self.reservation = None;
        self.battle
            .get_or_insert_with(|| Battle::new(self.mode, self.scenario.unwrap_or_default()))
    }
}

pub struct Battle {
    pub world: World,
    pub snapshots: watch::Sender<Utf8Bytes>,
    participants: HashMap<u32, (u64, u64)>,
    mode: RoomMode,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum BattleMessage<'a> {
    Snapshot { world: &'a World },
}

impl Battle {
    fn new(mode: RoomMode, scenario: ScenarioId) -> Self {
        let (snapshots, _) = watch::channel(Utf8Bytes::from_static(""));
        Self {
            world: World::for_room(mode, scenario),
            snapshots,
            participants: HashMap::new(),
            mode,
        }
    }

    pub fn join(&mut self, account_id: u64, character: &Character) -> Option<u32> {
        let id = self.world.join_character(account_id, character)?;
        if self.mode == RoomMode::Survival {
            self.participants
                .insert(id, (account_id, self.world.best_record().score));
        }
        Some(id)
    }

    pub fn leave(&mut self, id: u32) -> Option<(u64, BestRecord)> {
        self.world.leave(id);
        let (account_id, starting_score) = self.participants.remove(&id)?;
        let best = self.world.best_record();
        (best.score > starting_score).then_some((account_id, best))
    }

    pub fn record_for(&self, account_id: u64) -> Option<BestRecord> {
        let best = self.world.best_record();
        self.participants
            .values()
            .any(|&(id, starting_score)| account_id == id && best.score > starting_score)
            .then_some(best)
    }

    pub fn publish(&self) {
        // A complete snapshot lets slow peers skip older values.
        let message = BattleMessage::Snapshot { world: &self.world };
        let payload = serde_json::to_string(&message).expect("serializable world");
        self.snapshots.send_replace(payload.into());
    }
}

pub fn remove_expired(rooms: &mut HashMap<String, Room>) {
    let now = Instant::now();
    rooms.retain(|_, room| room.reservation.is_none_or(|(_, deadline)| deadline > now));
}

pub fn valid_id(room: &str) -> bool {
    (1..=24).contains(&room.len())
        && room
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn default_title(id: &str) -> String {
    if id == "training" {
        "훈련장".to_owned()
    } else {
        id.to_owned()
    }
}

#[derive(Serialize)]
struct Summary<'a> {
    id: &'a str,
    title: &'a str,
    players: usize,
    mode: RoomMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    scenario: Option<ScenarioId>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing<'a> {
    rooms: Vec<Summary<'a>>,
    recent: Option<RecentRoom>,
    max_players: usize,
    record: BestRecord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRoom {
    title: String,
    #[serde(default)]
    mode: RoomMode,
    scenario: Option<ScenarioId>,
}

pub async fn list(State(app): State<App>, headers: HeaderMap) -> Result<Response, auth::Error> {
    let session = app.auth.require_session(&headers).await?;
    app.auth.require_character(session.account_id).await?;
    let recent = app.auth.recent_room(session.account_id).await?;
    let record = records::best(&app, session.account_id).await?;
    let mut rooms = app.rooms.lock().await;
    remove_expired(&mut rooms);
    let mut summary: Vec<_> = rooms
        .iter()
        .map(|(id, room)| Summary {
            id,
            title: &room.title,
            players: room.player_count(),
            mode: room.mode,
            scenario: room.scenario,
        })
        .collect();
    summary.sort_by(|a, b| {
        b.players
            .cmp(&a.players)
            .then(a.title.cmp(b.title))
            .then(a.id.cmp(b.id))
    });
    Ok(uncached(Json(Listing {
        rooms: summary,
        recent,
        max_players: MAX_PLAYERS,
        record,
    })))
}

fn room_error(status: StatusCode, message: &str) -> Response {
    uncached((status, Json(json!({"error": message}))))
}

fn reserve(
    rooms: &mut HashMap<String, Room>,
    id: String,
    title: String,
    account_id: u64,
    mode: RoomMode,
    scenario: Option<ScenarioId>,
) -> Response {
    if let Some(room) = rooms.get(&id) {
        if room.player_count() >= MAX_PLAYERS {
            return room_error(StatusCode::CONFLICT, "room_full");
        }
        return uncached(Json(json!({"id": id, "mode": room.mode})));
    }
    if rooms.len() >= MAX_ROOMS {
        return room_error(StatusCode::SERVICE_UNAVAILABLE, "room_limit");
    }
    if rooms.values().any(|room| {
        room.reservation
            .is_some_and(|(owner, _)| owner == account_id)
    }) {
        return room_error(StatusCode::CONFLICT, "room_pending");
    }
    rooms.insert(
        id.clone(),
        Room::reserved(title, mode, scenario, account_id),
    );
    uncached((StatusCode::CREATED, Json(json!({"id": id, "mode": mode}))))
}

pub async fn create(
    State(app): State<App>,
    headers: HeaderMap,
    Json(request): Json<CreateRoom>,
) -> Result<Response, auth::Error> {
    if !same_origin(&headers) {
        return Ok(room_error(StatusCode::FORBIDDEN, "origin"));
    }
    let session = app.auth.require_session(&headers).await?;
    app.auth.require_character(session.account_id).await?;
    let Some(title) = normalized_name(&request.title, 24) else {
        return Ok(room_error(StatusCode::BAD_REQUEST, "invalid_title"));
    };
    let mut rooms = app.rooms.lock().await;
    remove_expired(&mut rooms);
    let id = loop {
        let candidate = format!("room-{:016x}", rand::random::<u64>());
        if !rooms.contains_key(&candidate) {
            break candidate;
        }
    };
    Ok(reserve(
        &mut rooms,
        id,
        title,
        session.account_id,
        request.mode,
        request.scenario,
    ))
}

pub async fn reopen(State(app): State<App>, headers: HeaderMap) -> Result<Response, auth::Error> {
    if !same_origin(&headers) {
        return Ok(room_error(StatusCode::FORBIDDEN, "origin"));
    }
    let session = app.auth.require_session(&headers).await?;
    app.auth.require_character(session.account_id).await?;
    let Some(recent) = app.auth.recent_room(session.account_id).await? else {
        return Ok(room_error(StatusCode::NOT_FOUND, "no_recent_room"));
    };
    let mut rooms = app.rooms.lock().await;
    remove_expired(&mut rooms);
    Ok(reserve(
        &mut rooms,
        recent.id,
        recent.title,
        session.account_id,
        recent.mode,
        recent.scenario,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservations_hold_a_directory_slot_without_starting_a_battle() {
        let mut rooms = HashMap::new();
        assert_eq!(
            reserve(
                &mut rooms,
                "room-a".to_owned(),
                "훈련 1".to_owned(),
                1,
                RoomMode::Scenario,
                Some(ScenarioId::Marsh),
            )
            .status(),
            StatusCode::CREATED
        );
        assert!(rooms["room-a"].battle.is_none());
        assert_eq!(rooms["room-a"].mode, RoomMode::Scenario);
        assert_eq!(rooms["room-a"].scenario, Some(ScenarioId::Marsh));
        assert_eq!(rooms["room-a"].player_count(), 0);
        assert_eq!(
            reserve(
                &mut rooms,
                "room-b".to_owned(),
                "훈련 2".to_owned(),
                1,
                RoomMode::Survival,
                None,
            )
            .status(),
            StatusCode::CONFLICT
        );
        rooms.get_mut("room-a").unwrap().reservation = Some((1, Instant::now()));
        remove_expired(&mut rooms);
        assert!(rooms.is_empty());
    }
}
