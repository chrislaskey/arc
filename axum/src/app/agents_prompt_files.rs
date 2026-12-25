//! Files pasted, dropped or attached in an agent's prompt:
//! `app_core::app::agents_prompt_files`, saved on the server, so it
//! takes the bearer token alone.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::agents_prompt_files::{self, PromptFile, PromptFileNew};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Saves the file in the project's artifacts directory, see
/// `agents_prompt_files::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(new): Json<PromptFileNew>,
) -> Result<(StatusCode, Json<PromptFile>), ApiError> {
    let file = agents_prompt_files::create(&deployment, &user, id, &new).await?;
    Ok((StatusCode::CREATED, Json(file)))
}
