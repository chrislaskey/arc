//! Prompts sent to the Quick Agent: `app_core::app::quick_agent_prompts`,
//! typed into its terminal on the server, so it takes the bearer token
//! alone.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use app_core::app::agents_prompts::PromptNew;
use app_core::app::quick_agent_prompts;
use app_core::app::server_state::ServerState;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Types the prompt into its terminal, see `quick_agent_prompts::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    State(state): State<Arc<ServerState>>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(new): Json<PromptNew>,
) -> Result<StatusCode, ApiError> {
    quick_agent_prompts::create(&deployment, &user, &state.quick_agent_starts, &new).await?;
    Ok(StatusCode::NO_CONTENT)
}
