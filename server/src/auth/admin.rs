use super::{Auth, Error, stored_character, stored_role};
use crate::game::{AdminStatValues, GameSettings, Role, StatOverrides};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::MySqlConnection;

const PAGE_SIZE: usize = 25;
const ACCOUNT_SEARCH: &str = "FROM accounts a LEFT JOIN characters c ON c.account_id = a.id
     WHERE (? = '' OR LOCATE(?, CONVERT(a.username USING utf8mb4)) > 0
            OR LOCATE(?, a.display_name) > 0 OR LOCATE(?, c.name) > 0)";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountSummary {
    id: String,
    username: String,
    display_name: String,
    email_verified: bool,
    created_at: u64,
    character: Option<AccountCharacter>,
}

#[derive(Serialize)]
struct AccountCharacter {
    name: String,
    role: Role,
}

#[derive(Serialize)]
pub struct AccountList {
    accounts: Vec<AccountSummary>,
    total: u64,
    next: Option<String>,
}

#[derive(Serialize)]
pub struct CharacterSummary {
    id: String,
    username: String,
    name: String,
    role: Role,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterList {
    characters: Vec<CharacterSummary>,
    next: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterDetails {
    #[serde(flatten)]
    character: CharacterSummary,
    revision: u32,
    generated: AdminStatValues,
    effective: AdminStatValues,
    overrides: StatOverrides,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatEdit {
    revision: u32,
    overrides: StatOverrides,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameSettingsEdit {
    pub revision: u32,
    pub settings: GameSettings,
}

impl Error {
    pub fn admin_required() -> Self {
        Self(StatusCode::FORBIDDEN, "admin_required")
    }

    fn character_not_found() -> Self {
        Self(StatusCode::NOT_FOUND, "character_not_found")
    }
}

impl Auth {
    pub async fn game_settings(&self) -> Result<GameSettingsEdit, Error> {
        let (revision, encoded) = sqlx::query_as::<_, (u32, Option<String>)>(
            "SELECT revision, CAST(settings AS CHAR CHARACTER SET utf8mb4)
             FROM game_settings WHERE id = 1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(Error::database)?;
        let settings = encoded
            .map(|value| serde_json::from_str::<GameSettings>(&value))
            .transpose()
            .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "invalid_settings"))?
            .unwrap_or_default();
        if !settings.valid() {
            return Err(Error(StatusCode::SERVICE_UNAVAILABLE, "invalid_settings"));
        }
        Ok(GameSettingsEdit { revision, settings })
    }

    pub async fn save_game_settings(
        &self,
        edit: GameSettingsEdit,
    ) -> Result<GameSettingsEdit, Error> {
        if !edit.settings.valid() {
            return Err(Error(StatusCode::BAD_REQUEST, "invalid_settings"));
        }
        let encoded = serde_json::to_string(&edit.settings).expect("validated game settings");
        let result = sqlx::query(
            "UPDATE game_settings SET settings = ?, revision = revision + 1
             WHERE id = 1 AND revision = ?",
        )
        .bind(encoded)
        .bind(edit.revision)
        .execute(&self.pool)
        .await
        .map_err(Error::database)?;
        if result.rows_affected() == 0 {
            return Err(Error(StatusCode::CONFLICT, "stale_revision"));
        }
        Ok(GameSettingsEdit {
            revision: edit.revision + 1,
            ..edit
        })
    }

    pub async fn is_admin(&self, account_id: u64) -> Result<bool, Error> {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM account_admins WHERE account_id = ?)",
        )
        .bind(account_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Error::database)
    }

    pub async fn admin_accounts(&self, search: &str, after: u64) -> Result<AccountList, Error> {
        let rows_query = format!(
            "SELECT a.id, CONVERT(a.username USING utf8mb4), a.display_name,
                    a.email_verified_at IS NOT NULL, CAST(UNIX_TIMESTAMP(a.created_at) AS UNSIGNED),
                    c.name, c.role
             {ACCOUNT_SEARCH} AND a.id > ? ORDER BY a.id LIMIT ?"
        );
        let count_query = format!("SELECT CAST(COUNT(*) AS UNSIGNED) {ACCOUNT_SEARCH}");
        let rows =
            sqlx::query_as::<_, (u64, String, String, bool, u64, Option<String>, Option<u8>)>(
                &rows_query,
            )
            .bind(search)
            .bind(search)
            .bind(search)
            .bind(search)
            .bind(after)
            .bind((PAGE_SIZE + 1) as u32)
            .fetch_all(&self.pool);
        let count = sqlx::query_scalar::<_, u64>(&count_query)
            .bind(search)
            .bind(search)
            .bind(search)
            .bind(search)
            .fetch_one(&self.pool);
        let (rows, total) = tokio::try_join!(rows, count).map_err(Error::database)?;
        let next = (rows.len() > PAGE_SIZE).then(|| rows[PAGE_SIZE - 1].0.to_string());
        let accounts = rows
            .into_iter()
            .take(PAGE_SIZE)
            .map(
                |(id, username, display_name, email_verified, created_at, name, role)| {
                    let character = name
                        .zip(role)
                        .map(|(name, role)| {
                            Ok::<_, Error>(AccountCharacter {
                                name,
                                role: stored_role(role)?,
                            })
                        })
                        .transpose()?;
                    Ok(AccountSummary {
                        id: id.to_string(),
                        username,
                        display_name,
                        email_verified,
                        created_at,
                        character,
                    })
                },
            )
            .collect::<Result<_, Error>>()?;
        Ok(AccountList {
            accounts,
            total,
            next,
        })
    }

    pub async fn admin_characters(&self, search: &str, after: u64) -> Result<CharacterList, Error> {
        let rows = sqlx::query_as::<_, (u64, String, String, u8)>(
            "SELECT c.account_id, CONVERT(a.username USING utf8mb4), c.name, c.role
             FROM characters c JOIN accounts a ON a.id = c.account_id
             WHERE c.account_id > ? AND (
                 ? = '' OR LOCATE(?, CONVERT(a.username USING utf8mb4)) > 0 OR LOCATE(?, c.name) > 0
             )
             ORDER BY c.account_id LIMIT ?",
        )
        .bind(after)
        .bind(search)
        .bind(search)
        .bind(search)
        .bind((PAGE_SIZE + 1) as u32)
        .fetch_all(&self.pool)
        .await
        .map_err(Error::database)?;
        let next = (rows.len() > PAGE_SIZE).then(|| rows[PAGE_SIZE - 1].0.to_string());
        let characters = rows
            .into_iter()
            .take(PAGE_SIZE)
            .map(|(id, username, name, role)| {
                Ok(CharacterSummary {
                    id: id.to_string(),
                    username,
                    name,
                    role: stored_role(role)?,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(CharacterList { characters, next })
    }

    pub async fn admin_character(&self, id: u64) -> Result<CharacterDetails, Error> {
        let mut connection = self.pool.acquire().await.map_err(Error::database)?;
        read_character(&mut connection, id).await
    }

    pub async fn save_character_stats(
        &self,
        id: u64,
        edit: StatEdit,
    ) -> Result<CharacterDetails, Error> {
        if !edit.overrides.valid() {
            return Err(Error(StatusCode::BAD_REQUEST, "invalid_stats"));
        }
        let overrides = serde_json::to_string(&edit.overrides).expect("validated stat values");
        let mut transaction = self.pool.begin().await.map_err(Error::database)?;
        let result = sqlx::query(
            "UPDATE characters SET stat_overrides = ?, stat_revision = stat_revision + 1
             WHERE account_id = ? AND stat_revision = ?",
        )
        .bind(overrides)
        .bind(id)
        .bind(edit.revision)
        .execute(&mut *transaction)
        .await
        .map_err(Error::database)?;
        let updated = read_character(&mut transaction, id).await?;
        if result.rows_affected() == 0 {
            return Err(Error(StatusCode::CONFLICT, "stale_revision"));
        }
        transaction.commit().await.map_err(Error::database)?;
        Ok(updated)
    }
}

async fn read_character(
    connection: &mut MySqlConnection,
    id: u64,
) -> Result<CharacterDetails, Error> {
    let (username, name, role, allocation, overrides, revision) =
        sqlx::query_as::<_, (String, String, u8, Vec<u8>, Option<String>, u32)>(
            "SELECT CONVERT(a.username USING utf8mb4), c.name, c.role, c.allocation,
                    CAST(c.stat_overrides AS CHAR CHARACTER SET utf8mb4), c.stat_revision
             FROM characters c JOIN accounts a ON a.id = c.account_id WHERE c.account_id = ?",
        )
        .bind(id)
        .fetch_optional(connection)
        .await
        .map_err(Error::database)?
        .ok_or_else(Error::character_not_found)?;
    let character = stored_character(name, role, allocation, overrides)?;
    let generated = character.generated_values();
    let effective = character.effective_values();
    Ok(CharacterDetails {
        character: CharacterSummary {
            id: id.to_string(),
            username,
            role: character.role,
            name: character.name,
        },
        revision,
        generated,
        effective,
        overrides: character.overrides,
    })
}
