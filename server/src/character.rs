use crate::{
    App,
    auth::{self, same_origin, uncached},
    game::Role,
    login_redirect, player_name,
};
use axum::{
    Json,
    extract::{OriginalUri, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateCharacter {
    name: String,
    role: Role,
}

pub async fn page(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    let session = match app.auth.session(&headers).await {
        Ok(Some(session)) => session,
        Ok(None) => return login_redirect(&uri),
        Err(error) => return error.into_response(),
    };
    match app.auth.character(session.account_id).await {
        Ok(Some(_)) => uncached(Redirect::temporary("/lobby")),
        Ok(None) => uncached(Html(include_str!("../templates/character.html"))),
        Err(error) => error.into_response(),
    }
}

pub async fn profile(State(app): State<App>, headers: HeaderMap) -> Result<Response, auth::Error> {
    let session = app.auth.require_session(&headers).await?;
    let character = app.auth.character(session.account_id).await?;
    Ok(uncached(Json(character.as_ref().map(|value| value.view()))))
}

pub async fn create(
    State(app): State<App>,
    headers: HeaderMap,
    Json(request): Json<CreateCharacter>,
) -> Result<Response, auth::Error> {
    if !same_origin(&headers) {
        return Ok(uncached((
            StatusCode::FORBIDDEN,
            Json(json!({"error":"origin"})),
        )));
    }
    let session = app.auth.require_session(&headers).await?;
    let Some(name) = player_name(&request.name) else {
        return Ok(uncached((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"invalid_name"})),
        )));
    };
    let character = app
        .auth
        .create_character(session.account_id, name, request.role)
        .await?;
    Ok(uncached(Json(character.view())))
}
