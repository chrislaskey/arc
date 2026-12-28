//! The Quick Agent's messages: `app_core::app::quick_agent_messages`.
//! Asking starts it on the server when it isn't running, so the route
//! takes the bearer token alone.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;

use app_core::app::agents_messages::AgentMessages;
use app_core::app::quick_agent_messages;
use app_core::app::server_state::ServerState;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Its status and messages, see `quick_agent_messages::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    State(state): State<Arc<ServerState>>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
) -> Result<Json<AgentMessages>, ApiError> {
    Ok(Json(
        quick_agent_messages::list(&deployment, &user, &state.quick_agent_starts).await?,
    ))
}
