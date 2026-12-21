//! Images pasted into an agent's prompt:
//! `app_core::app::agents_prompt_images`, saved on the server, so it
//! takes the bearer token alone.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::agents_prompt_images::{self, PromptImage, PromptImageNew};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Saves the image in the project's artifacts directory, see
/// `agents_prompt_images::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(new): Json<PromptImageNew>,
) -> Result<(StatusCode, Json<PromptImage>), ApiError> {
    let image = agents_prompt_images::create(&deployment, &user, id, &new).await?;
    Ok((StatusCode::CREATED, Json(image)))
}
