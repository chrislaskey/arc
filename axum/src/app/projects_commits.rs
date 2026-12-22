//! Commits of a project's worktree: `app_core::app::projects_commits`,
//! made by git on the server, so it takes the bearer token alone: a page
//! open in a signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::projects_commits::{self, CommitCreated, CommitNew};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Commits every change in the project's worktree, see
/// `projects_commits::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(new): Json<CommitNew>,
) -> Result<(StatusCode, Json<CommitCreated>), ApiError> {
    let created = projects_commits::create(&deployment, &user, id, &new).await?;
    Ok((StatusCode::CREATED, Json(created)))
}
