//! Restart: `app_core::app::quick_agent_terminals`, a new terminal for
//! the Quick Agent on the server's machine, so it takes the bearer token
//! alone.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use app_core::app::quick_agent::QuickAgent;
use app_core::app::quick_agent_terminals;
use app_core::app::server_state::ServerState;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Ends its terminal and starts a new one, see
/// `quick_agent_terminals::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    State(state): State<Arc<ServerState>>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
) -> Result<(StatusCode, Json<QuickAgent>), ApiError> {
    let restarted =
        quick_agent_terminals::create(&deployment, &user, &state.quick_agent_starts).await?;
    Ok((StatusCode::CREATED, Json(restarted)))
}
