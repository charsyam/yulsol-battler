use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version,
    password_hash::SaltString,
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use email_address::EmailAddress;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{MySqlConnection, MySqlPool, mysql::MySqlPoolOptions};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{Semaphore, broadcast},
    time,
};

use crate::game::{BestRecord, Character, Role, RoomMode, ScenarioId, StatOverrides, StatRoll};

pub mod admin;
mod email;
pub mod history;
use email::{EnrollInput, Mailer, VerifyInput, challenge_error};

const ACCESS_LIFETIME: u64 = 3600;
const REFRESH_LIFETIME: u64 = 30 * 24 * 3600;
const CONNECTION_HEADER: &str = "x-sprite-connection";
const ATTEMPT_WINDOW: Duration = Duration::from_secs(60);
const ATTEMPTS_PER_WINDOW: u8 = 20;
type TokenHash = [u8; 32];

#[derive(Clone, Copy)]
enum Cookie {
    Access,
    Refresh,
    Challenge,
}

impl Cookie {
    fn name(self) -> &'static str {
        match self {
            Self::Access => "sprite_access",
            Self::Refresh => "sprite_refresh",
            Self::Challenge => "sprite_email_challenge",
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Access => "/",
            Self::Refresh | Self::Challenge => "/api/auth",
        }
    }
}

#[derive(Clone)]
pub enum SessionEvent {
    Revoked(TokenHash),
    Renewed {
        hash: TokenHash,
        connection: String,
        expires_at: u64,
    },
}

#[derive(Clone)]
pub struct Auth {
    pool: MySqlPool,
    mailer: Mailer,
    secure_cookie: bool,
    dummy_hash: Arc<str>,
    password_slots: Arc<Semaphore>,
    attempts: Arc<Mutex<HashMap<IpAddr, (Instant, u8)>>>,
    events: broadcast::Sender<SessionEvent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    username: String,
    pub display_name: String,
}

pub struct Session {
    pub account: Account,
    pub account_id: u64,
    session_hash: TokenHash,
    access_expires_at: u64,
    refresh_expires_at: u64,
}

#[derive(Serialize)]
pub struct RecentRoom {
    pub id: String,
    pub title: String,
    pub mode: RoomMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<ScenarioId>,
}

impl Session {
    pub fn access_remaining(&self) -> u64 {
        remaining(self.access_expires_at)
    }

    pub fn renewable(&self) -> bool {
        self.access_expires_at < self.refresh_expires_at
    }

    fn signed_in(self) -> SignedIn {
        SignedIn::new(
            self.account,
            self.access_expires_at,
            self.refresh_expires_at,
        )
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignedIn {
    #[serde(flatten)]
    account: Account,
    access_expires_in: u64,
    renewable: bool,
}

impl SignedIn {
    fn new(account: Account, access_expires_at: u64, refresh_expires_at: u64) -> Self {
        Self {
            account,
            access_expires_in: remaining(access_expires_at),
            renewable: access_expires_at < refresh_expires_at,
        }
    }
}

struct Token {
    value: String,
    hash: TokenHash,
}

impl Token {
    fn random() -> Self {
        let bytes = rand::random::<[u8; 32]>();
        Self {
            value: URL_SAFE_NO_PAD.encode(bytes),
            hash: Sha256::digest(bytes).into(),
        }
    }
}

struct Grant {
    token: Token,
    expires_at: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Credentials {
    username: String,
    password: String,
    display_name: Option<String>,
    email: Option<String>,
}

#[derive(Debug)]
pub struct Error(StatusCode, &'static str);

impl Error {
    fn database(error: sqlx::Error) -> Self {
        eprintln!("Authentication database error: {error}");
        Self(StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    }

    fn busy() -> Self {
        Self(StatusCode::TOO_MANY_REQUESTS, "busy")
    }

    fn credentials() -> Self {
        Self(StatusCode::UNAUTHORIZED, "invalid_credentials")
    }

    fn login_required() -> Self {
        Self(StatusCode::UNAUTHORIZED, "login_required")
    }

    pub fn character_required() -> Self {
        Self(StatusCode::FORBIDDEN, "character_required")
    }

    fn invalid_character_data() -> Self {
        Self(StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        uncached((self.0, Json(serde_json::json!({"error": self.1}))))
    }
}

fn stored_role(role: u8) -> Result<Role, Error> {
    Role::ALL
        .get(usize::from(role))
        .copied()
        .ok_or_else(Error::invalid_character_data)
}

fn stored_character(
    name: String,
    role: u8,
    allocation: Vec<u8>,
    overrides: Option<String>,
) -> Result<Character, Error> {
    let overrides = overrides
        .as_deref()
        .map(serde_json::from_str::<StatOverrides>)
        .transpose()
        .map_err(|_| Error::invalid_character_data())?
        .unwrap_or_default();
    if !overrides.valid() {
        return Err(Error::invalid_character_data());
    }
    Ok(Character {
        name,
        role: stored_role(role)?,
        roll: StatRoll::from_bytes(allocation).ok_or_else(Error::invalid_character_data)?,
        overrides,
    })
}

fn now() -> u64 {
    unix_time().as_secs()
}

fn unix_time() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after Unix epoch")
}

fn remaining(expires_at: u64) -> u64 {
    expires_at.saturating_sub(now())
}

pub fn uncached(response: impl IntoResponse) -> Response {
    let mut response = response.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let uri = origin
        .to_str()
        .ok()
        .and_then(|origin| origin.parse::<Uri>().ok());
    let authority = uri
        .as_ref()
        .filter(|uri| matches!(uri.scheme_str(), Some("http" | "https")))
        .and_then(Uri::authority)
        .map(|authority| authority.as_str());
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    authority.is_some() && authority == host
}

fn require_origin(headers: &HeaderMap) -> Result<(), Error> {
    if same_origin(headers) {
        Ok(())
    } else {
        Err(Error(StatusCode::FORBIDDEN, "origin"))
    }
}

fn username(value: &str) -> Option<String> {
    let value = value.trim();
    ((3..=24).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    .then(|| value.to_ascii_lowercase())
}

fn valid_password(password: &str) -> bool {
    password.len() <= 512 && (8..=128).contains(&password.chars().count())
}

fn email_address(value: &str) -> Option<String> {
    let value = value.trim();
    if value.len() > 254 || value.chars().any(|ch| ch.is_control()) {
        return None;
    }
    let email = value.parse::<EmailAddress>().ok()?;
    // Store just the address, with a single spelling for case-insensitive uniqueness.
    let address = email.email().to_lowercase();
    (address == value.to_lowercase() && address.len() <= 254).then_some(address)
}

fn password_hasher() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::encode_b64(&rand::random::<[u8; 16]>())?;
    Ok(password_hasher()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn hash_token(token: &str) -> Option<TokenHash> {
    if token.len() != 43 {
        return None;
    }
    let mut bytes = [0u8; 32];
    let length = URL_SAFE_NO_PAD.decode_slice(token, &mut bytes).ok()?;
    (length == bytes.len()).then(|| Sha256::digest(bytes).into())
}

fn token_from(headers: &HeaderMap, cookie: Cookie) -> Option<TokenHash> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .find_map(|(key, value)| (key == cookie.name()).then(|| hash_token(value)).flatten())
}

pub fn connection_key() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 16]>())
}

impl Auth {
    pub async fn connect(
        database_url: &str,
        secure_cookie: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mailer = Mailer::from_env()?;
        let pool = MySqlPoolOptions::new()
            .max_connections(12)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let dummy_hash = hash_password(&URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()))
            .map_err(|_| std::io::Error::other("could not initialize password hashing"))?;
        Ok(Self {
            pool,
            mailer,
            secure_cookie,
            dummy_hash: Arc::from(dummy_hash),
            password_slots: Arc::new(Semaphore::new(4)),
            attempts: Arc::default(),
            events: broadcast::channel(128).0,
        })
    }

    pub fn routes(&self) -> Router {
        Router::new()
            .route("/api/auth/register", post(register))
            .route("/api/auth/login", post(login))
            .route("/api/auth/me", get(me))
            .route("/api/auth/refresh", post(refresh))
            .route("/api/auth/verify-email", post(verify_email))
            .route("/api/auth/enroll-email", post(enroll_email))
            .route("/api/auth/logout", post(logout))
            .layer(DefaultBodyLimit::max(4096))
            .with_state(self.clone())
    }

    pub async fn ping(&self) -> Result<(), Error> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(Error::database)?;
        Ok(())
    }

    fn limit(&self, ip: IpAddr) -> Result<(), Error> {
        let mut attempts = self.attempts.lock().expect("authentication rate limiter");
        attempts.retain(|_, (start, _)| start.elapsed() < ATTEMPT_WINDOW);
        let (_, count) = attempts.entry(ip).or_insert_with(|| (Instant::now(), 0));
        if *count >= ATTEMPTS_PER_WINDOW {
            return Err(Error::busy());
        }
        *count += 1;
        Ok(())
    }

    async fn password_work<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Error> {
        let permit = self
            .password_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::busy())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work()
        })
        .await
        .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "unavailable"))
    }

    pub async fn session(&self, headers: &HeaderMap) -> Result<Option<Session>, Error> {
        let Some(hash) = token_from(headers, Cookie::Access) else {
            return Ok(None);
        };
        let time = now();
        let row = sqlx::query_as::<_, (u64, String, String, Vec<u8>, u64, u64)>(
            "SELECT accounts.id, CONVERT(accounts.username USING utf8mb4), accounts.display_name, \
                    sessions.token_hash, access_tokens.expires_at, sessions.expires_at \
             FROM access_tokens JOIN sessions ON sessions.token_hash = access_tokens.session_hash \
             JOIN accounts ON accounts.id = sessions.account_id \
             WHERE access_tokens.token_hash = ? AND access_tokens.expires_at > ? AND sessions.expires_at > ?",
        )
        .bind(hash.as_slice())
        .bind(time)
        .bind(time)
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::database)?;
        Ok(row.map(
            |(
                account_id,
                username,
                display_name,
                session_hash,
                access_expires_at,
                refresh_expires_at,
            )| {
                Session {
                    account: Account {
                        username,
                        display_name,
                    },
                    account_id,
                    session_hash: session_hash
                        .try_into()
                        .expect("session digest is BINARY(32)"),
                    access_expires_at,
                    refresh_expires_at,
                }
            },
        ))
    }

    pub async fn require_session(&self, headers: &HeaderMap) -> Result<Session, Error> {
        self.session(headers)
            .await?
            .ok_or_else(Error::login_required)
    }

    pub async fn character(&self, account_id: u64) -> Result<Option<Character>, Error> {
        let data = sqlx::query_as::<_, (String, u8, Vec<u8>, Option<String>)>(
            "SELECT name, role, allocation, CAST(stat_overrides AS CHAR CHARACTER SET utf8mb4)
             FROM characters WHERE account_id = ?",
        )
        .bind(account_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::database)?;
        data.map(|(name, role, allocation, overrides)| {
            stored_character(name, role, allocation, overrides)
        })
        .transpose()
    }

    pub async fn require_character(&self, account_id: u64) -> Result<Character, Error> {
        self.character(account_id)
            .await?
            .ok_or_else(Error::character_required)
    }

    pub async fn create_character(
        &self,
        account_id: u64,
        name: String,
        role: Role,
    ) -> Result<Character, Error> {
        let roll = StatRoll::random(&mut rand::rng());
        let role_index = Role::ALL
            .iter()
            .position(|&candidate| candidate == role)
            .expect("known role") as u8;
        sqlx::query(
            "INSERT INTO characters (account_id, name, role, allocation) VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE account_id = account_id",
        )
        .bind(account_id)
        .bind(name)
        .bind(role_index)
        .bind(roll.bytes())
        .execute(&self.pool)
        .await
        .map_err(Error::database)?;
        self.require_character(account_id).await
    }

    pub async fn recent_room(&self, account_id: u64) -> Result<Option<RecentRoom>, Error> {
        let room = sqlx::query_as::<_, (String, String, u8, u8)>(
            "SELECT CONVERT(room_id USING utf8mb4), title, mode, scenario_id FROM recent_rooms WHERE account_id = ?",
        )
        .bind(account_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::database)?;
        Ok(room.map(|(id, title, mode, scenario)| RecentRoom {
            id,
            title,
            mode: match mode {
                1 => RoomMode::Scenario,
                2 => RoomMode::Pvp,
                _ => RoomMode::Survival,
            },
            scenario: (mode == 1).then(|| ScenarioId::from_database(scenario)),
        }))
    }

    pub async fn best_record(&self, account_id: u64) -> Result<BestRecord, Error> {
        let (score, longest_chain) = sqlx::query_as::<_, (u64, u32)>(
            "SELECT best_score, longest_chain FROM player_records WHERE account_id = ?",
        )
        .bind(account_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::database)?
        .unwrap_or_default();
        Ok(BestRecord {
            score,
            longest_chain,
        })
    }

    pub async fn save_record(&self, account_id: u64, record: BestRecord) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO player_records (account_id, best_score, longest_chain)
             SELECT id, score, chain FROM (
                 SELECT id, ? AS score, ? AS chain FROM accounts WHERE id = ?
             ) AS entry
             ON DUPLICATE KEY UPDATE
                 best_score = GREATEST(player_records.best_score, entry.score),
                 longest_chain = GREATEST(player_records.longest_chain, entry.chain)",
        )
        .bind(record.score)
        .bind(record.longest_chain)
        .bind(account_id)
        .execute(&self.pool)
        .await
        .map_err(Error::database)?;
        Ok(())
    }

    pub async fn remember_room(
        &self,
        account_id: u64,
        room_id: &str,
        title: &str,
        mode: RoomMode,
        scenario: Option<ScenarioId>,
    ) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO recent_rooms (account_id, room_id, title, mode, scenario_id) VALUES (?, ?, ?, ?, ?) AS played
             ON DUPLICATE KEY UPDATE room_id = played.room_id, title = played.title,
                 mode = played.mode, scenario_id = played.scenario_id",
        )
        .bind(account_id)
        .bind(room_id)
        .bind(title)
        .bind(match mode {
            RoomMode::Survival => 0_u8,
            RoomMode::Scenario => 1,
            RoomMode::Pvp => 2,
        })
        .bind(scenario.unwrap_or_default() as u8)
        .execute(&self.pool)
        .await
        .map_err(Error::database)?;
        Ok(())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SessionEvent> {
        self.events.subscribe()
    }

    pub async fn wait_for_end(
        &self,
        session: &Session,
        connection_key: &str,
        mut events: broadcast::Receiver<SessionEvent>,
    ) {
        let mut deadline = session.access_expires_at;
        let delay = |at| Duration::from_secs(at).saturating_sub(unix_time());
        let expires = time::sleep(delay(deadline));
        tokio::pin!(expires);
        loop {
            tokio::select! {
                biased;
                _ = &mut expires => return,
                result = events.recv() => match result {
                    Ok(SessionEvent::Revoked(hash)) if hash == session.session_hash => return,
                    Ok(SessionEvent::Renewed { hash, connection, expires_at })
                        if hash == session.session_hash && connection == connection_key && expires_at > deadline => {
                            deadline = expires_at;
                            expires.as_mut().reset(time::Instant::now() + delay(deadline));
                        }
                    Ok(_) => {},
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let active = sqlx::query_scalar::<_, u64>("SELECT expires_at FROM sessions WHERE token_hash = ? AND expires_at > ?")
                            .bind(session.session_hash.as_slice()).bind(now()).fetch_optional(&self.pool).await;
                        if !matches!(active, Ok(Some(_))) { return; }
                    }
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        }
    }

    pub async fn clear_expired(self) {
        let mut interval = time::interval(Duration::from_secs(3600));
        interval.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            for query in [
                "DELETE FROM sessions WHERE expires_at <= ?",
                "DELETE FROM access_tokens WHERE expires_at <= ?",
                "DELETE FROM email_challenges WHERE expires_at <= ?",
            ] {
                if let Err(error) = sqlx::query(query).bind(now()).execute(&self.pool).await {
                    Error::database(error);
                }
            }
        }
    }

    fn cookie(&self, cookie: Cookie, token: &str, max_age: u64) -> HeaderValue {
        let secure = if self.secure_cookie { "; Secure" } else { "" };
        let name = cookie.name();
        let path = cookie.path();
        HeaderValue::from_str(&format!(
            "{name}={token}; Path={path}; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"
        ))
        .expect("base64url token is a valid cookie")
    }

    fn signed_in(
        &self,
        status: StatusCode,
        account: Account,
        access: Grant,
        refresh_expires_at: u64,
        refresh: Option<Token>,
    ) -> Response {
        let signed_in = SignedIn::new(account, access.expires_at, refresh_expires_at);
        let mut response = uncached((status, Json(signed_in)));
        response.headers_mut().append(
            header::SET_COOKIE,
            self.cookie(
                Cookie::Access,
                &access.token.value,
                remaining(access.expires_at),
            ),
        );
        if let Some(token) = refresh {
            response.headers_mut().append(
                header::SET_COOKIE,
                self.cookie(Cookie::Refresh, &token.value, remaining(refresh_expires_at)),
            );
        }
        response
    }
}

async fn issue_session(
    connection: &mut MySqlConnection,
    account: u64,
) -> Result<(Grant, Grant), Error> {
    let refresh = Grant {
        token: Token::random(),
        expires_at: now() + REFRESH_LIFETIME,
    };
    sqlx::query("INSERT INTO sessions (token_hash, account_id, expires_at) VALUES (?, ?, ?)")
        .bind(refresh.token.hash.as_slice())
        .bind(account)
        .bind(refresh.expires_at)
        .execute(&mut *connection)
        .await
        .map_err(Error::database)?;
    let access = issue_access(connection, refresh.token.hash, refresh.expires_at).await?;
    Ok((access, refresh))
}

async fn issue_access(
    connection: &mut MySqlConnection,
    session_hash: TokenHash,
    refresh_expires_at: u64,
) -> Result<Grant, Error> {
    let time = now();
    if refresh_expires_at <= time {
        return Err(Error::login_required());
    }
    let access = Grant {
        token: Token::random(),
        expires_at: (time + ACCESS_LIFETIME).min(refresh_expires_at),
    };
    sqlx::query(
        "INSERT INTO access_tokens (token_hash, session_hash, expires_at) VALUES (?, ?, ?)",
    )
    .bind(access.token.hash.as_slice())
    .bind(session_hash.as_slice())
    .bind(access.expires_at)
    .execute(connection)
    .await
    .map_err(Error::database)?;
    Ok(access)
}

async fn register(
    State(auth): State<Auth>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> Result<Response, Error> {
    require_origin(&headers)?;
    auth.limit(remote.ip())?;
    let Some(username) = username(&input.username) else {
        return Err(Error(StatusCode::BAD_REQUEST, "invalid_username"));
    };
    let Some(display_name) = input.display_name.as_deref().and_then(super::player_name) else {
        return Err(Error(StatusCode::BAD_REQUEST, "invalid_display_name"));
    };
    let Some(email) = input.email.as_deref().and_then(email_address) else {
        return Err(Error(StatusCode::BAD_REQUEST, "invalid_email"));
    };
    if !valid_password(&input.password) {
        return Err(Error(StatusCode::BAD_REQUEST, "invalid_password"));
    }
    let password_hash = auth
        .password_work(move || hash_password(&input.password))
        .await?
        .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "unavailable"))?;
    sqlx::query(
        "INSERT INTO accounts (username, display_name, password_hash, email) VALUES (?, ?, ?, ?)",
    )
    .bind(&username)
    .bind(&display_name)
    .bind(password_hash)
    .bind(email)
    .execute(&auth.pool)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            Error(StatusCode::CONFLICT, "account_taken")
        } else {
            Error::database(error)
        }
    })?;
    Ok(uncached((
        StatusCode::CREATED,
        Json(Account {
            username,
            display_name,
        }),
    )))
}

async fn login(
    State(auth): State<Auth>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> Result<Response, Error> {
    require_origin(&headers)?;
    auth.limit(remote.ip())?;
    let username = username(&input.username).ok_or_else(Error::credentials)?;
    if !valid_password(&input.password) {
        return Err(Error::credentials());
    }
    let found = sqlx::query_as::<_, (u64, String)>(
        "SELECT id, password_hash FROM accounts WHERE username = ?",
    )
    .bind(&username)
    .fetch_optional(&auth.pool)
    .await
    .map_err(Error::database)?;
    let hash = found
        .as_ref()
        .map_or(auth.dummy_hash.as_ref(), |(_, hash)| hash)
        .to_owned();
    let valid = auth
        .password_work(move || {
            PasswordHash::new(&hash).is_ok_and(|parsed| {
                password_hasher()
                    .verify_password(input.password.as_bytes(), &parsed)
                    .is_ok()
            })
        })
        .await?;
    let (id, _) = found.filter(|_| valid).ok_or_else(Error::credentials)?;
    let mut tx = auth.pool.begin().await.map_err(Error::database)?;
    let pending = auth.mailer.prepare(&mut tx, id).await?;
    tx.commit().await.map_err(Error::database)?;
    auth.send_challenge(pending).await
}

async fn verify_email(
    State(auth): State<Auth>,
    headers: HeaderMap,
    Json(input): Json<VerifyInput>,
) -> Result<Response, Error> {
    require_origin(&headers)?;
    let hash = token_from(&headers, Cookie::Challenge).ok_or_else(challenge_error)?;
    auth.verify_code(hash, input).await
}

async fn enroll_email(
    State(auth): State<Auth>,
    headers: HeaderMap,
    Json(input): Json<EnrollInput>,
) -> Result<Response, Error> {
    require_origin(&headers)?;
    let hash = token_from(&headers, Cookie::Challenge).ok_or_else(challenge_error)?;
    auth.enroll_email(hash, input).await
}

async fn me(State(auth): State<Auth>, headers: HeaderMap) -> Result<Response, Error> {
    let session = auth
        .session(&headers)
        .await?
        .ok_or_else(Error::login_required)?;
    Ok(uncached(Json(session.signed_in())))
}

async fn refresh(State(auth): State<Auth>, headers: HeaderMap) -> Result<Response, Error> {
    require_origin(&headers)?;
    let hash = token_from(&headers, Cookie::Refresh).ok_or_else(Error::login_required)?;
    let mut tx = auth.pool.begin().await.map_err(Error::database)?;
    let (username, display_name, refresh_expires_at) = sqlx::query_as::<_, (String, String, u64)>(
        "SELECT CONVERT(accounts.username USING utf8mb4), accounts.display_name, sessions.expires_at \
         FROM sessions JOIN accounts ON accounts.id = sessions.account_id \
         WHERE sessions.token_hash = ? AND sessions.expires_at > ? FOR UPDATE",
    ).bind(hash.as_slice()).bind(now()).fetch_optional(&mut *tx).await.map_err(Error::database)?
        .ok_or_else(Error::login_required)?;
    let access = issue_access(&mut tx, hash, refresh_expires_at).await?;
    tx.commit().await.map_err(Error::database)?;
    if let Some(connection) = headers
        .get(CONNECTION_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| {
            value.len() == 22
                && value
                    .bytes()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
        })
    {
        let _ = auth.events.send(SessionEvent::Renewed {
            hash,
            connection: connection.to_owned(),
            expires_at: access.expires_at,
        });
    }
    Ok(auth.signed_in(
        StatusCode::OK,
        Account {
            username,
            display_name,
        },
        access,
        refresh_expires_at,
        None,
    ))
}

async fn logout(State(auth): State<Auth>, headers: HeaderMap) -> Result<Response, Error> {
    require_origin(&headers)?;
    let mut session_hash = token_from(&headers, Cookie::Refresh).map(Vec::from);
    if session_hash.is_none()
        && let Some(access) = token_from(&headers, Cookie::Access)
    {
        session_hash = sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT session_hash FROM access_tokens WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(access.as_slice())
        .bind(now())
        .fetch_optional(&auth.pool)
        .await
        .map_err(Error::database)?;
    }
    if let Some(hash) = session_hash {
        let hash: TokenHash = hash.try_into().expect("session digest is BINARY(32)");
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash.as_slice())
            .execute(&auth.pool)
            .await
            .map_err(Error::database)?;
        let _ = auth.events.send(SessionEvent::Revoked(hash));
    }
    let mut response = uncached(StatusCode::NO_CONTENT);
    for cookie in [Cookie::Access, Cookie::Refresh, Cookie::Challenge] {
        response
            .headers_mut()
            .append(header::SET_COOKIE, auth.cookie(cookie, "", 0));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_token_round_trips_and_only_its_digest_is_used() {
        let bytes = [39; 32];
        let key = URL_SAFE_NO_PAD.encode(bytes);
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("other=hello; {}={key}", Cookie::Access.name())
                .parse()
                .unwrap(),
        );
        assert_eq!(
            token_from(&headers, Cookie::Access),
            Some(Sha256::digest(bytes).into())
        );
        assert_eq!(token_from(&headers, Cookie::Refresh), None);
        assert_eq!(hash_token(&key[..42]), None);
        assert_eq!(hash_token(&"*".repeat(43)), None);
    }

    #[test]
    fn email_is_required_as_a_single_normalized_address() {
        assert_eq!(
            email_address(" Play.Test+MORE@Example.ORG ").as_deref(),
            Some("play.test+more@example.org")
        );
        assert!(email_address("missing-at.example.org").is_none());
        assert!(email_address("Player <play@example.org>").is_none());
        assert!(email_address("play@example.org\r\nCc: another@example.org").is_none());
    }

    #[test]
    fn account_ids_normalize_and_passwords_are_hashed() {
        assert_eq!(username(" Sprite_Fan ").as_deref(), Some("sprite_fan"));
        assert_eq!(username("한글"), None);
        assert!(!valid_password("short"));
        let password = "별빛기사_테스트_25";
        assert!(valid_password(password));
        let hash = hash_password(password).unwrap();
        assert!(hash.starts_with("$argon2id$"));
        let parsed = PasswordHash::new(&hash).unwrap();
        assert!(
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        );
        assert!(
            Argon2::default()
                .verify_password(b"wrong", &parsed)
                .is_err()
        );
    }
}
