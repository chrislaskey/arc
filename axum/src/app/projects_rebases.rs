//! Rebases of a project's branch: `app_core::app::projects_rebases`,
//! run by git on the server, so it takes the bearer token alone: a page
//! open in a signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::projects_rebases::{self, RebaseCreated};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Rebases the project's branch onto its base branch, see
/// `projects_rebases::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<RebaseCreated>), ApiError> {
    let created = projects_rebases::create(&deployment, &user, id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}
