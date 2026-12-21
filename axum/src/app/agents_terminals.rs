//! Continue: `app_core::app::agents_terminals`, a new terminal for a
//! stopped agent on the server's machine, so it takes the bearer token
//! alone.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::agents_terminals;
use app_core::data::app_agents::Agent;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Starts a new terminal for the stopped agent, resuming its session,
/// see `agents_terminals::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Agent>), ApiError> {
    let agent = agents_terminals::create(&deployment, &user, id).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}
