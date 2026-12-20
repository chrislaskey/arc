//! The projects API: `app_core::app::projects` as JSON, for the
//! request's user. A device reads projects here too, see
//! `app_core::sync::online_reads`. Creating one runs git on the server,
//! so it takes the bearer token alone: a page open in a signed-in
//! browser can't reach it.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::projects::{self, ProjectNew};
use app_core::data::app_projects::Project;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::{CurrentUser, CurrentUserFromBearerToken};

/// What a list asks: the community whose projects it shows.
#[derive(Deserialize)]
pub struct ProjectsListQuery {
    pub community_id: Uuid,
}

/// The community's projects, newest first, see `projects::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<ProjectsListQuery>,
) -> Result<Json<Vec<Project>>, ApiError> {
    Ok(Json(
        projects::list(&deployment, &user, query.community_id).await?,
    ))
}

/// One project, see `projects::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Project>, ApiError> {
    Ok(Json(projects::get(&deployment, &user, id).await?))
}

/// A new project and its worktree, see `projects::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(new): Json<ProjectNew>,
) -> Result<(StatusCode, Json<Project>), ApiError> {
    let project = projects::create(&deployment, &user, &new).await?;
    Ok((StatusCode::CREATED, Json(project)))
}
