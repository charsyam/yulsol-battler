use super::{Auth, Error, Session, stored_role};
use crate::game::{Character, Role, RoomMode, ScenarioId};
use serde::Serialize;

const PAGE_SIZE: usize = 25;

type EntryRow = (
    u64,
    u64,
    String,
    String,
    String,
    u8,
    String,
    String,
    u8,
    Option<u8>,
    u64,
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomEntry {
    id: String,
    account_id: String,
    username: String,
    display_name: String,
    character_name: String,
    role: Role,
    room_id: String,
    room_title: String,
    mode: RoomMode,
    scenario: Option<ScenarioId>,
    entered_at: u64,
}

#[derive(Serialize)]
pub struct RoomEntryList {
    entries: Vec<RoomEntry>,
    next: Option<String>,
}

fn mode_code(mode: RoomMode) -> u8 {
    match mode {
        RoomMode::Survival => 0,
        RoomMode::Scenario => 1,
        RoomMode::Pvp => 2,
    }
}

impl Auth {
    pub async fn record_room_entry(
        &self,
        session: &Session,
        character: &Character,
        room_id: &str,
        room_title: &str,
        mode: RoomMode,
        scenario: Option<ScenarioId>,
    ) -> Result<(), Error> {
        let role = Role::ALL
            .iter()
            .position(|role| *role == character.role)
            .ok_or_else(Error::invalid_character_data)? as u8;
        sqlx::query(
            "INSERT INTO room_entry_history
             (account_id, username, display_name, character_name, role, room_id, room_title, mode, scenario_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(session.account_id)
        .bind(&session.account.username)
        .bind(&session.account.display_name)
        .bind(&character.name)
        .bind(role)
        .bind(room_id)
        .bind(room_title)
        .bind(mode_code(mode))
        .bind(scenario.map(|value| value as u8))
        .execute(&self.pool)
        .await
        .map_err(Error::database)?;
        Ok(())
    }

    pub async fn room_entry_history(
        &self,
        search: &str,
        before: u64,
        mode: Option<RoomMode>,
    ) -> Result<RoomEntryList, Error> {
        let rows = sqlx::query_as::<_, EntryRow>(
            "SELECT id, account_id, username, display_name, character_name, role,
                    CONVERT(room_id USING utf8mb4), room_title, mode, scenario_id,
                    CAST(UNIX_TIMESTAMP(entered_at) * 1000 AS UNSIGNED)
             FROM room_entry_history
             WHERE (? = 0 OR id < ?) AND (? IS NULL OR mode = ?)
               AND (? = '' OR LOCATE(?, username) > 0 OR LOCATE(?, display_name) > 0
                    OR LOCATE(?, character_name) > 0 OR LOCATE(?, room_title) > 0 OR LOCATE(?, CONVERT(room_id USING utf8mb4)) > 0)
             ORDER BY id DESC LIMIT 26",
        )
        .bind(before).bind(before)
        .bind(mode.map(mode_code)).bind(mode.map(mode_code))
        .bind(search).bind(search).bind(search).bind(search).bind(search).bind(search)
        .fetch_all(&self.pool).await.map_err(Error::database)?;
        let has_next = rows.len() > PAGE_SIZE;
        let entries = rows
            .into_iter()
            .take(PAGE_SIZE)
            .map(|row| {
                let (
                    id,
                    account_id,
                    username,
                    display_name,
                    character_name,
                    role,
                    room_id,
                    room_title,
                    mode,
                    scenario,
                    entered_at,
                ) = row;
                let mode = match mode {
                    0 => RoomMode::Survival,
                    1 => RoomMode::Scenario,
                    2 => RoomMode::Pvp,
                    _ => return Err(Error::invalid_character_data()),
                };
                let scenario = if mode == RoomMode::Scenario {
                    Some(match scenario.unwrap_or_default() {
                        0 => ScenarioId::Ruins,
                        1 => ScenarioId::Marsh,
                        2 => ScenarioId::Glacier,
                        3 => ScenarioId::Eclipse,
                        4 => ScenarioId::Fortress,
                        _ => return Err(Error::invalid_character_data()),
                    })
                } else {
                    None
                };
                Ok(RoomEntry {
                    id: id.to_string(),
                    account_id: account_id.to_string(),
                    username,
                    display_name,
                    character_name,
                    role: stored_role(role)?,
                    room_id,
                    room_title,
                    mode,
                    scenario,
                    entered_at,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let next = has_next.then(|| {
            entries
                .last()
                .expect("a full page has a last row")
                .id
                .clone()
        });
        Ok(RoomEntryList { entries, next })
    }
}
