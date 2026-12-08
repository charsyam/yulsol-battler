use crate::{
    App,
    auth::{
        Error, Session,
        admin::{GameSettingsEdit, StatEdit},
        same_origin, uncached,
    },
    login_redirect,
};
use axum::{
    Json,
    extract::{OriginalUri, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

async fn check_access(app: &App, session: Session) -> Result<(), Error> {
    if app.admin_open || app.auth.is_admin(session.account_id).await? {
        Ok(())
    } else {
        Err(Error::admin_required())
    }
}

async fn require_access(app: &App, headers: &HeaderMap) -> Result<(), Error> {
    check_access(app, app.auth.require_session(headers).await?).await
}

pub async fn page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    render_page(
        &app,
        &uri,
        &headers,
        include_str!("../templates/admin.html"),
    )
    .await
}

pub async fn accounts_page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    render_page(
        &app,
        &uri,
        &headers,
        include_str!("../templates/admin-accounts.html"),
    )
    .await
}

pub async fn history_page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    render_page(
        &app,
        &uri,
        &headers,
        include_str!("../templates/admin-history.html"),
    )
    .await
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    before: u64,
    mode: Option<crate::game::RoomMode>,
}

pub async fn history(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    let search = query.q.trim();
    if search.chars().count() > 64 {
        return Ok(uncached((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"invalid_search"})),
        )));
    }
    Ok(uncached(Json(
        app.auth
            .room_entry_history(search, query.before, query.mode)
            .await?,
    )))
}

async fn render_page(
    app: &App,
    uri: &axum::http::Uri,
    headers: &HeaderMap,
    template: &'static str,
) -> Response {
    let session = match app.auth.session(headers).await {
        Ok(Some(session)) => session,
        Ok(None) => return login_redirect(uri),
        Err(error) => return error.into_response(),
    };
    match check_access(app, session).await {
        Ok(()) => uncached(Html(template)),
        Err(error) => error.into_response(),
    }
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    after: u64,
}

pub async fn list(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    let search = query.q.trim();
    if search.chars().count() > 32 {
        return Ok(uncached((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"invalid_search"})),
        )));
    }
    Ok(uncached(Json(
        app.auth.admin_characters(search, query.after).await?,
    )))
}

pub async fn accounts(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    let search = query.q.trim();
    if search.chars().count() > 32 {
        return Ok(uncached((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"invalid_search"})),
        )));
    }
    Ok(uncached(Json(
        app.auth.admin_accounts(search, query.after).await?,
    )))
}

pub async fn detail(
    State(app): State<App>,
    Path(id): Path<u64>,
    headers: HeaderMap,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    Ok(uncached(Json(app.auth.admin_character(id).await?)))
}

pub async fn save(
    State(app): State<App>,
    Path(id): Path<u64>,
    headers: HeaderMap,
    Json(edit): Json<StatEdit>,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    if !same_origin(&headers) {
        return Ok(uncached((
            StatusCode::FORBIDDEN,
            Json(json!({"error":"origin"})),
        )));
    }
    Ok(uncached(Json(
        app.auth.save_character_stats(id, edit).await?,
    )))
}

pub async fn game_settings(State(app): State<App>, headers: HeaderMap) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    Ok(uncached(Json(*app.settings.borrow())))
}

pub async fn save_game_settings(
    State(app): State<App>,
    headers: HeaderMap,
    Json(edit): Json<GameSettingsEdit>,
) -> Result<Response, Error> {
    require_access(&app, &headers).await?;
    if !same_origin(&headers) {
        return Ok(uncached((
            StatusCode::FORBIDDEN,
            Json(json!({"error":"origin"})),
        )));
    }
    let saved = app.auth.save_game_settings(edit).await?;
    app.settings.send_if_modified(|current| {
        if saved.revision > current.revision {
            *current = saved;
            true
        } else {
            false
        }
    });
    Ok(uncached(Json(saved)))
}
