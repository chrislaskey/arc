//! Files pasted, dropped or attached in a prompt to the Quick Agent:
//! `app_core::app::quick_agent_prompt_files`, saved on the server, so it
//! takes the bearer token alone.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use app_core::app::agents_prompt_files::{PromptFile, PromptFileNew};
use app_core::app::quick_agent_prompt_files;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Saves the file in its files directory, see
/// `quick_agent_prompt_files::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(new): Json<PromptFileNew>,
) -> Result<(StatusCode, Json<PromptFile>), ApiError> {
    let file = quick_agent_prompt_files::create(&deployment, &user, &new).await?;
    Ok((StatusCode::CREATED, Json(file)))
}
