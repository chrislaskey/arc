//! A project's code changes API: `app_core::app::code_changes` as JSON,
//! for the request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, Query, State};
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::code_changes::{self, CodeChanges, FileChange};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The changed file a whole-file request names, by its path.
#[derive(Deserialize)]
pub struct FileQuery {
    pub path: String,
}

/// The project's changes against its base branch, see `code_changes::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<CodeChanges>, ApiError> {
    Ok(Json(code_changes::list(&deployment, &user, id).await?))
}

/// One changed file with every line, see `code_changes::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Query(query): Query<FileQuery>,
) -> Result<Json<FileChange>, ApiError> {
    Ok(Json(
        code_changes::get(&deployment, &user, id, &query.path).await?,
    ))
}
