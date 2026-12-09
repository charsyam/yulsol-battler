mod admin;
mod assets;
mod auth;
mod character;
mod game;
mod lobby;
mod records;

use assets::Assets;
use auth::{Auth, Session, admin::GameSettingsEdit, same_origin, uncached};
use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, OriginalUri, Query, State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    serve::ListenerExt,
};
use futures_util::{Sink, SinkExt, StreamExt};
use game::{
    ArenaLayout, Character, Command, GameSettings, MAP_HEIGHT, MAP_WIDTH, MAX_PLAYERS, Role,
    SKILL_MANA_COSTS,
};
use lobby::{MAX_ROOMS, Room, default_title, remove_expired, valid_id};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap, env, error::Error, net::SocketAddr, path::PathBuf, sync::Arc,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex, watch},
    time,
};
use tower_http::services::ServeDir;

const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(35);
const JOIN_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Clone)]
struct App {
    assets: Arc<Assets>,
    auth: Auth,
    rooms: Arc<Mutex<HashMap<String, Room>>>,
    room_activity: watch::Sender<bool>,
    admin_open: bool,
    settings: watch::Sender<GameSettingsEdit>,
    pending_records: Arc<records::PendingRecords>,
}

#[derive(Deserialize)]
struct Join {
    room: Option<String>,
    layout: Option<u8>,
    listed: Option<u8>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum LobbyInput {
    Join,
}

fn player_name(name: &str) -> Option<String> {
    normalized_name(name, 16)
}

fn normalized_name(name: &str, max_len: usize) -> Option<String> {
    if name.chars().any(|ch| {
        ch.is_control()
            || matches!(ch, '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    }) {
        return None;
    }
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (1..=max_len)
        .contains(&name.chars().count())
        .then_some(name)
}

async fn upgrade(
    State(app): State<App>,
    Query(join): Query<Join>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let room = join.room.unwrap_or_else(|| "training".to_owned());
    if !valid_id(&room) {
        return (StatusCode::BAD_REQUEST, "Invalid room name").into_response();
    }
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "Origin must match the game server").into_response();
    }
    let events = app.auth.subscribe();
    let session = match app.auth.session(&headers).await {
        Ok(Some(session)) => session,
        Ok(None) => return uncached((StatusCode::UNAUTHORIZED, "Login required")),
        Err(error) => return error.into_response(),
    };
    if !matches!(join.layout, Some(2..=15)) {
        return uncached((
            StatusCode::UPGRADE_REQUIRED,
            "Reload the game to use the current client",
        ));
    }
    let character = match app.auth.require_character(session.account_id).await {
        Ok(character) => character,
        Err(error) => return error.into_response(),
    };
    let auth = app.auth.clone();

    ws.max_message_size(2048)
        .max_frame_size(2048)
        .write_buffer_size(0)
        .max_write_buffer_size(512 * 1024)
        .on_upgrade(move |socket| async move {
            let connection = auth::connection_key();
            let session_end = auth.wait_for_end(&session, &connection, events);
            connect(
                app,
                (
                    room,
                    join.listed == Some(1),
                    join.layout.unwrap_or_default(),
                ),
                socket,
                &session,
                character,
                &connection,
                session_end,
            )
            .await;
        })
}

async fn send(sink: &mut (impl Sink<Message> + Unpin), message: Message) -> bool {
    matches!(
        time::timeout(WRITE_TIMEOUT, sink.send(message)).await,
        Ok(Ok(()))
    )
}

fn snapshot(value: &str) -> Message {
    Message::Text(value.to_owned().into())
}

fn session_closed() -> Message {
    Message::Close(Some(CloseFrame {
        code: 4001,
        reason: "Login required".into(),
    }))
}

async fn connect(
    app: App,
    (name, listed, client_layout): (String, bool, u8),
    mut socket: WebSocket,
    session: &Session,
    character: Character,
    connection: &str,
    session_end: impl Future<Output = ()>,
) {
    tokio::pin!(session_end);
    let first = tokio::select! {
        biased;
        _ = &mut session_end => {
            send(&mut socket, session_closed()).await;
            return;
        }
        message = time::timeout(JOIN_TIMEOUT, socket.recv()) => message,
    };
    let Ok(Some(Ok(Message::Text(raw)))) = first else {
        return;
    };
    if serde_json::from_str::<LobbyInput>(&raw).is_err() {
        return;
    }
    if client_layout < 15 {
        send(&mut socket, snapshot(r#"{"type":"update_required"}"#)).await;
        return;
    }
    let nickname = &character.name;
    let admitted = {
        let mut rooms = app.rooms.lock().await;
        remove_expired(&mut rooms);
        let exists = rooms.contains_key(&name);
        let was_empty = rooms.values().all(|room| room.player_count() == 0);
        if listed && !exists {
            Err("room_closed")
        } else if rooms.len() >= MAX_ROOMS && !exists {
            Err("full")
        } else {
            let room = rooms
                .entry(name.clone())
                .or_insert_with(|| Room::new(default_title(&name)));
            if room.player_count() >= MAX_PLAYERS {
                Err("full")
            } else {
                let title = room.title.clone();
                let mode = room.mode;
                let scenario = room.scenario;
                let battle = room.battle();
                battle.world.set_settings(app.settings.borrow().settings);
                if let Some(id) = battle.join(session.account_id, &character) {
                    battle.publish();
                    if was_empty {
                        app.room_activity.send_replace(true);
                    }
                    Ok((
                        id,
                        battle.snapshots.subscribe(),
                        battle.world.arena_layout().clone(),
                        title,
                        mode,
                        scenario,
                    ))
                } else {
                    Err("already_joined")
                }
            }
        }
    };
    let (id, mut snapshots, layout, title, mode, scenario) = match admitted {
        Ok(values) => values,
        Err(kind) => {
            send(&mut socket, snapshot(&json!({ "type": kind }).to_string())).await;
            return;
        }
    };
    if let Err(error) = app
        .auth
        .record_room_entry(session, &character, &name, &title, mode, scenario)
        .await
    {
        eprintln!("Could not record room entry: {error:?}");
        let mut rooms = app.rooms.lock().await;
        if let Some(battle) = rooms.get_mut(&name).and_then(|room| room.battle.as_mut()) {
            battle.leave(id);
            battle.publish();
            if battle.world.count() == 0 {
                rooms.remove(&name);
            }
        }
        if rooms.values().all(|room| room.player_count() == 0) {
            app.room_activity.send_replace(false);
        }
        drop(rooms);
        send(&mut socket, snapshot(r#"{"type":"entry_unavailable"}"#)).await;
        return;
    }
    if let Err(error) = app
        .auth
        .remember_room(session.account_id, &name, &title, mode, scenario)
        .await
    {
        eprintln!("Could not save recent room: {error:?}");
    }
    let welcome = json!({
        "type": "welcome", "id": id, "name": nickname, "manaCosts": SKILL_MANA_COSTS, "arena": layout,
        "walkSpeeds": Role::ALL.map(|role| (role, role.base_walk_speed())),
        "surgeMultiplier": game::SURGE_MULTIPLIER,
        "roomTitle": title,
        "mode": mode,
        "connection": connection, "accessExpiresIn": session.access_remaining(), "renewable": session.renewable()
    }).to_string();
    let initial = snapshots.borrow_and_update().clone();
    if send(&mut socket, Message::Text(welcome.into())).await
        && send(&mut socket, Message::Text(initial)).await
    {
        let (mut outgoing, mut incoming) = socket.split();
        let read = async {
            let mut quota = 90;
            let mut refill = time::Instant::now();
            loop {
                match time::timeout(READ_TIMEOUT, incoming.next()).await {
                    Ok(Some(Ok(Message::Text(raw)))) => {
                        if refill.elapsed() >= Duration::from_secs(1) {
                            refill = time::Instant::now();
                            quota = 90;
                        }
                        if quota == 0 {
                            break;
                        }
                        quota -= 1;
                        if let Ok(command) = serde_json::from_str::<Command>(&raw) {
                            let mut rooms = app.rooms.lock().await;
                            if let Some(battle) =
                                rooms.get_mut(&name).and_then(|room| room.battle.as_mut())
                            {
                                battle.world.command(id, command);
                            }
                        }
                    }
                    Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
                    Err(_) => {
                        eprintln!("WebSocket read timed out in {name} for player {id}");
                        break;
                    }
                    _ => break,
                }
            }
        };
        let write = async {
            let mut ping = time::interval(Duration::from_secs(10));
            ping.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
            loop {
                let message = tokio::select! {
                    result = snapshots.changed() => {
                        if result.is_err() { break; }
                        Message::Text(snapshots.borrow_and_update().clone())
                    }
                    _ = ping.tick() => Message::Ping(Default::default()),
                };
                if !send(&mut outgoing, message).await {
                    eprintln!("WebSocket write stopped in {name} for player {id}");
                    break;
                }
            }
        };
        // A slow snapshot write must not delay receipt of movement or release commands.
        let ended = tokio::select! {
            biased;
            _ = &mut session_end => true,
            _ = read => false,
            _ = write => false,
        };
        if ended {
            send(&mut outgoing, session_closed()).await;
        }
    }

    let mut rooms = app.rooms.lock().await;
    if let Some(battle) = rooms.get_mut(&name).and_then(|room| room.battle.as_mut()) {
        if let Some((account_id, record)) = battle.leave(id) {
            app.pending_records.add(account_id, record);
        }
        if battle.world.count() == 0 {
            rooms.remove(&name);
            if rooms.values().all(|room| room.player_count() == 0) {
                app.room_activity.send_replace(false);
            }
        } else {
            battle.publish();
        }
    }
}

async fn play_page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    match game_page_access(&app, &headers, &uri).await {
        Ok(_) => {
            let mut online = false;
            let mut has_room = false;
            for (key, value) in
                url::form_urlencoded::parse(uri.query().unwrap_or_default().as_bytes())
            {
                match key.as_ref() {
                    "online" => online = value == "1",
                    "room" => has_room = valid_id(&value),
                    _ => {}
                }
            }
            if online && !has_room {
                return uncached(Redirect::temporary("/lobby"));
            }
            let page = include_str!("../templates/play.html")
                .replace("{{map_width}}", &MAP_WIDTH.to_string())
                .replace("{{map_height}}", &MAP_HEIGHT.to_string());
            uncached(Html(page))
        }
        Err(response) => response,
    }
}

async fn home_page() -> Response {
    uncached(Html(include_str!("../templates/home.html")))
}

async fn lobby_page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    match game_page_access(&app, &headers, &uri).await {
        Ok(account_id) if uri.path() == "/lobby" => match records::best(&app, account_id).await {
            Ok(record) => {
                let page = include_str!("../templates/lobby.html")
                    .replace("{{best_score}}", &record.score.to_string())
                    .replace("{{longest_chain}}", &record.longest_chain.to_string());
                uncached(Html(page))
            }
            Err(error) => error.into_response(),
        },
        Ok(_) => {
            let target = uri
                .query()
                .map_or_else(|| "/lobby".to_owned(), |query| format!("/lobby?{query}"));
            uncached(Redirect::temporary(&target))
        }
        Err(response) => response,
    }
}

async fn game_page_access(
    app: &App,
    headers: &HeaderMap,
    uri: &axum::http::Uri,
) -> Result<u64, Response> {
    let session = app
        .auth
        .session(headers)
        .await
        .map_err(IntoResponse::into_response)?
        .ok_or_else(|| login_redirect(uri))?;
    match app.auth.character(session.account_id).await {
        Ok(Some(_)) => Ok(session.account_id),
        Ok(None) => Err(uncached(Redirect::temporary("/character"))),
        Err(error) => Err(error.into_response()),
    }
}

fn login_redirect(uri: &axum::http::Uri) -> Response {
    let next = uri
        .path_and_query()
        .map_or("/lobby", |value| value.as_str());
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("next", next)
        .finish();
    uncached(Redirect::temporary(&format!("/login?{query}")))
}

async fn health(State(app): State<App>) -> Result<Json<serde_json::Value>, auth::Error> {
    app.auth.ping().await?;
    let rooms = app.rooms.lock().await;
    let (active, players) = rooms
        .values()
        .map(Room::player_count)
        .filter(|&count| count > 0)
        .fold((0, 0), |(rooms, players), count| {
            (rooms + 1, players + count)
        });
    Ok(Json(
        json!({ "status": "ok", "rooms": active, "players": players }),
    ))
}

#[derive(Serialize)]
struct PracticeArena {
    #[serde(flatten)]
    layout: ArenaLayout,
    settings: GameSettings,
}

async fn practice_arena(State(app): State<App>, headers: HeaderMap) -> Response {
    let result = async {
        let session = app.auth.require_session(&headers).await?;
        app.auth.require_character(session.account_id).await?;
        Ok::<_, auth::Error>(uncached(Json(PracticeArena {
            layout: ArenaLayout::random(),
            settings: app.settings.borrow().settings,
        })))
    }
    .await;
    match result {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

async fn simulate(app: App) {
    let mut activity = app.room_activity.subscribe();
    let mut clock = time::interval(Duration::from_nanos(1_000_000_000 / 30));
    clock.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut publish = false;
    loop {
        let idle = !*activity.borrow_and_update();
        if idle {
            if activity.wait_for(|active| *active).await.is_err() {
                return;
            }
            clock.reset();
            publish = false;
        }
        clock.tick().await;
        publish = !publish;
        let mut rooms = app.rooms.lock().await;
        let settings = app.settings.borrow().settings;
        for battle in rooms.values_mut().filter_map(|room| room.battle.as_mut()) {
            battle.world.set_settings(settings);
            battle.world.step(&app.assets);
            if publish {
                battle.publish();
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let root = env::var_os("SPRITE_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sites/sprite-lab/dist")
        });
    let bind = env::var("SPRITE_BIND").unwrap_or_else(|_| "0.0.0.0:8001".to_owned());
    let database_url = env::var("SPRITE_DATABASE_URL")?;
    let secure_cookie = env::var("SPRITE_COOKIE_SECURE").as_deref() == Ok("true");
    let auth = Auth::connect(&database_url, secure_cookie).await?;
    let settings = auth
        .game_settings()
        .await
        .map_err(|_| std::io::Error::other("Could not load game settings"))?;
    let app = App {
        assets: Arc::new(Assets::load(&root)?),
        auth: auth.clone(),
        rooms: Arc::default(),
        room_activity: watch::channel(false).0,
        admin_open: env::var("SPRITE_ADMIN_OPEN").as_deref() == Ok("true"),
        settings: watch::channel(settings).0,
        pending_records: Arc::default(),
    };
    let routes = Router::new()
        .route("/health", get(health))
        .route("/", get(home_page))
        .route("/online", get(lobby_page))
        .route("/lobby", get(lobby_page))
        .route("/admin", get(admin::page))
        .route("/admin/accounts", get(admin::accounts_page))
        .route("/admin/history", get(admin::history_page))
        .route("/api/admin/history", get(admin::history))
        .route("/api/admin/accounts", get(admin::accounts))
        .route("/api/admin/characters", get(admin::list))
        .route(
            "/api/admin/game-settings",
            get(admin::game_settings)
                .put(admin::save_game_settings)
                .layer(DefaultBodyLimit::max(2048)),
        )
        .route(
            "/api/admin/characters/{id}",
            get(admin::detail)
                .put(admin::save)
                .layer(DefaultBodyLimit::max(2048)),
        )
        .route("/character", get(character::page))
        .route(
            "/api/character",
            get(character::profile)
                .post(character::create)
                .layer(DefaultBodyLimit::max(1024)),
        )
        .route("/play.html", get(play_page))
        .route("/api/arena", get(practice_arena))
        .route(
            "/api/rooms",
            get(lobby::list)
                .post(lobby::create)
                .layer(DefaultBodyLimit::max(1024)),
        )
        .route("/api/rooms/reopen", post(lobby::reopen))
        .route(
            "/login",
            get(|| async { uncached(Html(include_str!("../templates/login.html"))) }),
        )
        .route("/ws", get(upgrade))
        .fallback_service(ServeDir::new(root))
        .with_state(app.clone())
        .merge(auth.routes());
    let listener = TcpListener::bind(&bind).await?;
    let legacy = match env::var("SPRITE_LEGACY_BIND") {
        Ok(address) => Some(TcpListener::bind(address).await?),
        Err(_) => None,
    };
    tokio::spawn(records::save_pending(app.clone()));
    tokio::spawn(simulate(app));
    tokio::spawn(auth.clear_expired());
    if let Some(legacy) = legacy {
        tokio::try_join!(serve(listener, routes.clone()), serve(legacy, routes))?;
    } else {
        serve(listener, routes).await?;
    }
    Ok(())
}

async fn serve(listener: TcpListener, routes: Router) -> std::io::Result<()> {
    eprintln!("YulSol Battler listening at {}", listener.local_addr()?);
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            eprintln!("Could not set TCP_NODELAY: {error}");
        }
    });
    axum::serve(
        listener,
        routes.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::player_name;

    #[test]
    fn player_names_accept_korean_and_normalize_spacing() {
        assert_eq!(player_name("  빛의   성자  ").as_deref(), Some("빛의 성자"));
        assert!(player_name(&"가".repeat(16)).is_some());
        assert!(player_name(&"가".repeat(17)).is_none());
        assert!(player_name(" \u{3000} ").is_none());
        assert!(player_name("가\u{202e}나").is_none());
        assert!(player_name("가\n나").is_none());
    }
}
