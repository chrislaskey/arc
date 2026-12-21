//! An agent's messages API: `app_core::app::agents_messages` as JSON,
//! for the request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::agents_messages::{self, AgentMessages};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The agent's status and messages, see `agents_messages::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<AgentMessages>, ApiError> {
    Ok(Json(agents_messages::list(&deployment, &user, id).await?))
}
