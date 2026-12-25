//! A project's artifacts API: `app_core::app::artifacts` as JSON, for
//! the request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::artifacts::{self, Artifact, ArtifactsList};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The project's artifacts, newest first, see `artifacts::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ArtifactsList>, ApiError> {
    Ok(Json(artifacts::list(&deployment, &user, id).await?))
}

/// One artifact, by its path from the directory, see `artifacts::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path((id, path)): Path<(Uuid, String)>,
) -> Result<Json<Artifact>, ApiError> {
    Ok(Json(artifacts::get(&deployment, &user, id, &path).await?))
}
