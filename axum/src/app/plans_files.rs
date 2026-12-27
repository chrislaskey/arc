//! A plan's files API: `app_core::app::plans_files` as JSON, for the
//! request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::plans_files::{self, PlanFile};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// A file of a plan, as lines, by its path from the plan's folder, see
/// `plans_files::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path((id, plan, path)): Path<(Uuid, String, String)>,
) -> Result<Json<PlanFile>, ApiError> {
    Ok(Json(
        plans_files::get(&deployment, &user, id, &plan, &path).await?,
    ))
}
