//! A project's git status API: `app_core::app::projects_git_statuses` as
//! JSON, for the request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::projects_git_statuses::{self, ProjectGitStatus};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The project's worktree's git status, see `projects_git_statuses::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Option<ProjectGitStatus>>, ApiError> {
    Ok(Json(
        projects_git_statuses::get(&deployment, &user, id).await?,
    ))
}
