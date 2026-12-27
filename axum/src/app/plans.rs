//! A project's plans API: `app_core::app::plans` as JSON, for the
//! request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::plans::{self, Plan, PlansList};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The project's plans, the last changed first, see `plans::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<PlansList>, ApiError> {
    Ok(Json(plans::list(&deployment, &user, id).await?))
}

/// A plan's plan.md as lines, with its open lines, see `plans::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path((id, plan)): Path<(Uuid, String)>,
) -> Result<Json<Plan>, ApiError> {
    Ok(Json(plans::get(&deployment, &user, id, &plan).await?))
}
