//! The Quick Agent's settings: `app_core::app::quick_agent`. Its start
//! command runs on the server, so both routes take the bearer token
//! alone: a page open in a signed-in browser can't reach them.

use axum::Json;
use axum::extract::State;

use app_core::app::quick_agent::{self, QuickAgent, QuickAgentSettings};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Its settings and status, see `quick_agent::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
) -> Result<Json<QuickAgent>, ApiError> {
    Ok(Json(quick_agent::get(&deployment, &user).await?))
}

/// Saves its settings, see `quick_agent::update`.
pub async fn update(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(settings): Json<QuickAgentSettings>,
) -> Result<Json<QuickAgent>, ApiError> {
    Ok(Json(
        quick_agent::update(&deployment, &user, &settings).await?,
    ))
}
