//! Show in terminal: `app_core::app::agents_terminal_windows`, which
//! opens a window on the server's machine, so it takes the bearer token
//! alone.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::agents_terminal_windows::{self, TerminalWindow};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Brings the agent's terminal to the front, see
/// `agents_terminal_windows::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<Json<TerminalWindow>, ApiError> {
    Ok(Json(
        agents_terminal_windows::create(&deployment, &user, id).await?,
    ))
}
