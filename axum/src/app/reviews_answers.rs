//! The review answers API: `app_core::app::reviews_answers` as JSON, for
//! the request's user, read from the agents' transcripts on the server.
//! A device reads them here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::reviews_answers::{self, ReviewAnswers};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The answers of the project's sent reviews with an open comment, see
/// `reviews_answers::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Vec<ReviewAnswers>>, ApiError> {
    Ok(Json(
        reviews_answers::list(&deployment, &user, project_id).await?,
    ))
}

/// The answers of the sent reviews of the project's plan with an open
/// comment, see `reviews_answers::list_in_plan`.
pub async fn list_in_plan(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path((project_id, plan)): Path<(Uuid, String)>,
) -> Result<Json<Vec<ReviewAnswers>>, ApiError> {
    Ok(Json(
        reviews_answers::list_in_plan(&deployment, &user, project_id, &plan).await?,
    ))
}

/// One sent review's answers, see `reviews_answers::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ReviewAnswers>, ApiError> {
    Ok(Json(reviews_answers::get(&deployment, &user, id).await?))
}
