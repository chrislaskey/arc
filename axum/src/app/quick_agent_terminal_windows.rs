//! Show terminal: `app_core::app::quick_agent_terminal_windows`, which
//! brings the Quick Agent's terminal to the front on the server's
//! machine, so it takes the bearer token alone.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use app_core::app::agents_terminal_windows::TerminalWindow;
use app_core::app::quick_agent_terminal_windows;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Brings its terminal to the front, see
/// `quick_agent_terminal_windows::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
) -> Result<(StatusCode, Json<TerminalWindow>), ApiError> {
    let shown = quick_agent_terminal_windows::create(&deployment, &user).await?;
    Ok((StatusCode::CREATED, Json(shown)))
}
