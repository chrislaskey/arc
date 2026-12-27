//! A project's plans API: `app_core::app::plans` as JSON, for the
//! request's user. A device reads it here too. New plan starts an agent
//! on the server's machine, so it takes the bearer token alone.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::plans::{self, Plan, PlanCreated, PlanNew, PlansList};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::{CurrentUser, CurrentUserFromBearerToken};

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

/// A new plan, with its agent started, see `plans::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(new): Json<PlanNew>,
) -> Result<(StatusCode, Json<PlanCreated>), ApiError> {
    let created = plans::create(&deployment, &user, id, &new).await?;
    Ok((StatusCode::CREATED, Json(created)))
}
