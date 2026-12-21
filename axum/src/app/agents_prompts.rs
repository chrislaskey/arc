//! Prompts sent to an agent: `app_core::app::agents_prompts`, typed
//! into its terminal on the server, so it takes the bearer token alone:
//! a page open in a signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::agents_prompts::{self, PromptNew};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Types the prompt into the agent's terminal, see
/// `agents_prompts::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(new): Json<PromptNew>,
) -> Result<StatusCode, ApiError> {
    agents_prompts::create(&deployment, &user, id, &new).await?;
    Ok(StatusCode::NO_CONTENT)
}
