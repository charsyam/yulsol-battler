use super::{
    Account, Auth, Cookie, Error, Token, TokenHash, email_address, issue_session, now, remaining,
    uncached,
};
use axum::{
    Json,
    http::{StatusCode, header},
    response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::MySqlConnection;
use std::{env, error::Error as StdError, io, sync::Arc, time::Duration};

const CODE_LIFETIME: u64 = 600;
const SEND_INTERVAL: u64 = 60;
const MAX_ATTEMPTS: u8 = 5;
type CodeMac = Hmac<Sha256>;

#[derive(Clone)]
pub(super) struct Mailer {
    smtp: Arc<AsyncSmtpTransport<Tokio1Executor>>,
    from: Mailbox,
    secret: [u8; 32],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChallengeStatus {
    verification_required: bool,
    needs_email: bool,
    email_hint: Option<String>,
    request_reference: Option<String>,
}

pub(super) struct Pending {
    token: Token,
    expires_at: u64,
    dispatch: Option<Dispatch>,
}

struct Dispatch {
    to: String,
    code: String,
    reference: String,
}

impl Dispatch {
    fn new(to: String) -> Self {
        Self {
            to,
            code: random_code(),
            reference: format!("M-{:08X}", rand::random::<u32>()),
        }
    }
}

#[derive(sqlx::FromRow)]
struct Challenge {
    destination: Option<String>,
    code_hash: Option<Vec<u8>>,
    expires_at: u64,
    attempts: u8,
    used: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VerifyInput {
    pub code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollInput {
    pub email: String,
}

impl Mailer {
    pub(super) fn from_env() -> Result<Self, Box<dyn StdError>> {
        let host = required_env("SPRITE_SMTP_HOST")?;
        let from = required_env("SPRITE_SMTP_FROM")?.parse()?;
        let secret = URL_SAFE_NO_PAD.decode(required_env("SPRITE_EMAIL_CODE_SECRET")?)?;
        let secret = secret
            .try_into()
            .map_err(|_| io::Error::other("SPRITE_EMAIL_CODE_SECRET must encode 32 bytes"))?;
        let security = env::var("SPRITE_SMTP_SECURITY").unwrap_or_else(|_| "starttls".to_owned());
        let (builder, default_port) = match security.as_str() {
            "starttls" => (
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)?,
                587,
            ),
            "tls" => (AsyncSmtpTransport::<Tokio1Executor>::relay(&host)?, 465),
            "none" if matches!(host.as_str(), "127.0.0.1" | "::1" | "localhost") => (
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host),
                25,
            ),
            _ => {
                return Err(io::Error::other(
                    "SPRITE_SMTP_SECURITY must specify starttls, tls, or none for loopback",
                )
                .into());
            }
        };
        let port = match env::var("SPRITE_SMTP_PORT") {
            Ok(port) => port.parse()?,
            Err(_) => default_port,
        };
        let mut builder = builder.port(port).timeout(Some(Duration::from_secs(15)));
        let username = env::var("SPRITE_SMTP_USERNAME")
            .ok()
            .filter(|value| !value.is_empty());
        let password = env::var("SPRITE_SMTP_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty());
        match (username, password) {
            (Some(username), Some(password)) => {
                builder = builder.credentials(Credentials::new(username, password))
            }
            (None, None) => {}
            _ => {
                return Err(io::Error::other(
                    "SMTP username and password must be configured together",
                )
                .into());
            }
        }
        Ok(Self {
            smtp: Arc::new(builder.build()),
            from,
            secret,
        })
    }

    fn mac(&self, hash: TokenHash, code: &str) -> CodeMac {
        let mut mac = CodeMac::new_from_slice(&self.secret).expect("valid HMAC key");
        mac.update(&hash);
        mac.update(code.as_bytes());
        mac
    }

    async fn send(&self, dispatch: &Dispatch) -> Result<(), Error> {
        let email = dispatch
            .to
            .parse::<Mailbox>()
            .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_email"))?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(email)
            .subject(format!("YulSol Battler 이메일 인증 번호 ({})", dispatch.reference))
            .header(ContentType::TEXT_PLAIN)
            .body(format!(
                "YulSol Battler 인증 번호는 {}입니다.\n요청 ID {}\n이 번호는 10분 동안 사용할 수 있습니다.",
                dispatch.code,
                dispatch.reference
            ))
            .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "email_delivery_failed"))?;
        self.smtp.send(message).await.map_err(|error| {
            eprintln!("Authentication email could not be sent: {error}");
            Error(StatusCode::SERVICE_UNAVAILABLE, "email_delivery_failed")
        })?;
        Ok(())
    }

    pub(super) async fn prepare(
        &self,
        tx: &mut MySqlConnection,
        account_id: u64,
    ) -> Result<Pending, Error> {
        let destination = sqlx::query_scalar::<_, Option<String>>(
            "SELECT email FROM accounts WHERE id = ? FOR UPDATE",
        )
        .bind(account_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(Error::database)?;
        let time = now();
        let recent = sqlx::query_scalar::<_, u64>(
            "SELECT resend_after FROM email_challenges WHERE account_id = ? AND used = FALSE",
        )
        .bind(account_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(Error::database)?;
        if recent.is_some_and(|deadline| deadline > time) {
            return Err(Error(StatusCode::TOO_MANY_REQUESTS, "email_wait"));
        }
        let token = Token::random();
        let dispatch = destination.map(Dispatch::new);
        let mac = dispatch
            .as_ref()
            .map(|message| self.mac(token.hash, &message.code).finalize().into_bytes());
        let expires_at = time + CODE_LIFETIME;
        sqlx::query(
            "INSERT INTO email_challenges (account_id, token_hash, destination, code_hash, expires_at, resend_after) \
             VALUES (?, ?, ?, ?, ?, ?) AS pending ON DUPLICATE KEY UPDATE token_hash = pending.token_hash, \
             destination = pending.destination, code_hash = pending.code_hash, expires_at = pending.expires_at, \
             resend_after = pending.resend_after, attempts = 0, used = FALSE",
        ).bind(account_id).bind(token.hash.as_slice()).bind(dispatch.as_ref().map(|value| value.to.as_str()))
            .bind(mac.as_ref().map(|digest| digest.as_ref() as &[u8])).bind(expires_at).bind(time + SEND_INTERVAL)
            .execute(tx).await.map_err(Error::database)?;
        Ok(Pending {
            token,
            expires_at,
            dispatch,
        })
    }
}

fn required_env(key: &str) -> Result<String, io::Error> {
    env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| io::Error::other(format!("{key} is required for email verification")))
}

fn random_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000))
}

fn masked_address(address: &str) -> Option<String> {
    let (local, domain) = address.rsplit_once('@')?;
    let mut letters = local.chars();
    let first = letters.next()?;
    let hidden = letters.count();
    if hidden == 0 {
        return Some(format!("*@{domain}"));
    }
    Some(format!("{first}{}@{domain}", "*".repeat(hidden)))
}

fn status(dispatch: Option<&Dispatch>) -> ChallengeStatus {
    ChallengeStatus {
        verification_required: true,
        needs_email: dispatch.is_none(),
        email_hint: dispatch.and_then(|message| masked_address(&message.to)),
        request_reference: dispatch.map(|message| message.reference.clone()),
    }
}

impl Auth {
    pub(super) async fn send_challenge(&self, pending: Pending) -> Result<Response, Error> {
        if let Some(dispatch) = &pending.dispatch {
            self.mailer.send(dispatch).await?;
        }
        Ok(uncached((
            StatusCode::ACCEPTED,
            [(
                header::SET_COOKIE,
                self.cookie(
                    Cookie::Challenge,
                    &pending.token.value,
                    remaining(pending.expires_at),
                ),
            )],
            Json(status(pending.dispatch.as_ref())),
        )))
    }

    pub(super) async fn enroll_email(
        &self,
        hash: TokenHash,
        input: EnrollInput,
    ) -> Result<Response, Error> {
        let to =
            email_address(&input.email).ok_or(Error(StatusCode::BAD_REQUEST, "invalid_email"))?;
        let mut tx = self.pool.begin().await.map_err(Error::database)?;
        let exists = sqlx::query_scalar::<_, u64>("SELECT id FROM accounts WHERE email = ?")
            .bind(&to)
            .fetch_optional(&mut *tx)
            .await
            .map_err(Error::database)?;
        if exists.is_some() {
            return Err(Error(StatusCode::CONFLICT, "account_taken"));
        }
        let time = now();
        let dispatch = Dispatch::new(to);
        let digest = self
            .mailer
            .mac(hash, &dispatch.code)
            .finalize()
            .into_bytes();
        let updated = sqlx::query(
            "UPDATE email_challenges SET destination = ?, code_hash = ?, expires_at = ?, resend_after = ? \
             WHERE token_hash = ? AND expires_at > ? AND destination IS NULL AND used = FALSE",
        ).bind(&dispatch.to).bind(digest.as_slice()).bind(time + CODE_LIFETIME).bind(time + SEND_INTERVAL)
            .bind(hash.as_slice()).bind(time).execute(&mut *tx).await.map_err(Error::database)?;
        if updated.rows_affected() != 1 {
            return Err(challenge_error());
        }
        tx.commit().await.map_err(Error::database)?;
        self.mailer.send(&dispatch).await?;
        Ok(uncached((
            StatusCode::ACCEPTED,
            Json(status(Some(&dispatch))),
        )))
    }

    pub(super) async fn verify_code(
        &self,
        hash: TokenHash,
        input: VerifyInput,
    ) -> Result<Response, Error> {
        if input.code.len() != 6 || !input.code.bytes().all(|value| value.is_ascii_digit()) {
            return Err(Error(StatusCode::BAD_REQUEST, "invalid_code"));
        }
        let mut tx = self.pool.begin().await.map_err(Error::database)?;
        let account_id = sqlx::query_scalar::<_, u64>(
            "SELECT account_id FROM email_challenges WHERE token_hash = ?",
        )
        .bind(hash.as_slice())
        .fetch_optional(&mut *tx)
        .await
        .map_err(Error::database)?
        .ok_or_else(challenge_error)?;
        let (username, display_name, existing) = sqlx::query_as::<_, (String, String, Option<String>)>(
            "SELECT CONVERT(username USING utf8mb4), display_name, email FROM accounts WHERE id = ? FOR UPDATE",
        ).bind(account_id).fetch_optional(&mut *tx).await.map_err(Error::database)?.ok_or_else(challenge_error)?;
        let pending = sqlx::query_as::<_, Challenge>(
            "SELECT destination, code_hash, expires_at, attempts, used FROM email_challenges WHERE token_hash = ? FOR UPDATE",
        ).bind(hash.as_slice()).fetch_optional(&mut *tx).await.map_err(Error::database)?.ok_or_else(challenge_error)?;
        if pending.used || pending.expires_at <= now() || pending.attempts >= MAX_ATTEMPTS {
            return Err(challenge_error());
        }
        let digest = pending.code_hash.ok_or_else(challenge_error)?;
        let destination = pending.destination.ok_or_else(challenge_error)?;
        if self
            .mailer
            .mac(hash, &input.code)
            .verify_slice(&digest)
            .is_err()
        {
            sqlx::query("UPDATE email_challenges SET attempts = attempts + 1 WHERE token_hash = ?")
                .bind(hash.as_slice())
                .execute(&mut *tx)
                .await
                .map_err(Error::database)?;
            tx.commit().await.map_err(Error::database)?;
            return Err(Error(StatusCode::UNAUTHORIZED, "invalid_code"));
        }
        if existing
            .as_deref()
            .is_some_and(|email| email != destination)
        {
            return Err(challenge_error());
        }
        sqlx::query("UPDATE accounts SET email = ?, email_verified_at = COALESCE(email_verified_at, CURRENT_TIMESTAMP) WHERE id = ?")
            .bind(&destination).bind(account_id).execute(&mut *tx).await.map_err(|error| {
                if error.as_database_error().is_some_and(|database| database.is_unique_violation()) {
                    Error(StatusCode::CONFLICT, "account_taken")
                } else { Error::database(error) }
            })?;
        sqlx::query(
            "UPDATE email_challenges SET used = TRUE, code_hash = NULL WHERE token_hash = ?",
        )
        .bind(hash.as_slice())
        .execute(&mut *tx)
        .await
        .map_err(Error::database)?;
        let (access, refresh) = issue_session(&mut tx, account_id).await?;
        tx.commit().await.map_err(Error::database)?;
        let mut response = self.signed_in(
            StatusCode::OK,
            Account {
                username,
                display_name,
            },
            access,
            refresh.expires_at,
            Some(refresh.token),
        );
        response
            .headers_mut()
            .append(header::SET_COOKIE, self.cookie(Cookie::Challenge, "", 0));
        Ok(response)
    }
}

pub(super) fn challenge_error() -> Error {
    Error(StatusCode::UNAUTHORIZED, "invalid_challenge")
}

#[cfg(test)]
mod tests {
    use super::masked_address;

    #[test]
    fn address_hint_keeps_the_length_of_the_local_part() {
        assert_eq!(
            masked_address("opening123@example.test").as_deref(),
            Some("o*********@example.test")
        );
        assert_eq!(
            masked_address("한글@example.test").as_deref(),
            Some("한*@example.test")
        );
        assert_eq!(
            masked_address("x@example.test").as_deref(),
            Some("*@example.test")
        );
        assert_eq!(masked_address("missing-at"), None);
    }
}
