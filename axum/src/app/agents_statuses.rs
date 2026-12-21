//! The agents' live status API: `app_core::app::agents_statuses` as
//! JSON, for the request's user. A device reads it here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::agents_statuses::{self, AgentLiveStatus};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The live status of each of the project's agents, see
/// `agents_statuses::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Vec<AgentLiveStatus>>, ApiError> {
    Ok(Json(
        agents_statuses::list(&deployment, &user, project_id).await?,
    ))
}
