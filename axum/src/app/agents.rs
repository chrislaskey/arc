//! The agents API: `app_core::app::agents` as JSON, for the request's
//! user. A device reads agents here too, see
//! `app_core::sync::online_reads`. Creating one starts a terminal on the
//! server, so it takes the bearer token alone: a page open in a
//! signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::agents::{self, AgentNew};
use app_core::data::app_agents::{Agent, AgentTerminal};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::{CurrentUser, CurrentUserFromBearerToken};

/// The project's agents, newest first, see `agents::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Vec<Agent>>, ApiError> {
    Ok(Json(agents::list(&deployment, &user, project_id).await?))
}

/// One agent, see `agents::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Agent>, ApiError> {
    Ok(Json(agents::get(&deployment, &user, id).await?))
}

/// Stops the agent: ends its terminal on the server and deletes it, see
/// `agents::delete`. It takes the bearer token alone, as create does.
pub async fn delete(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    agents::delete(&deployment, &user, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The terminals agents can start in on the server, see
/// `agents::terminals_list`.
pub async fn terminals_list(
    State(deployment): State<Deployment>,
    CurrentUser(_user): CurrentUser,
) -> Result<Json<Vec<AgentTerminal>>, ApiError> {
    Ok(Json(agents::terminals_list(&deployment).await?))
}

/// A new agent in the project's worktree, see `agents::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(project_id): Path<Uuid>,
    Json(new): Json<AgentNew>,
) -> Result<(StatusCode, Json<Agent>), ApiError> {
    let agent = agents::create(&deployment, &user, project_id, &new).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}
