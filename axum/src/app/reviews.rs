//! The reviews API: `app_core::app::reviews` as JSON, for the request's
//! user. A device reads reviews here too. Submitting one starts its
//! agent's terminal on the server, so it takes the bearer token alone: a
//! page open in a signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::reviews::{self, ReviewSubmit, ReviewWithComments};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::{CurrentUser, CurrentUserFromBearerToken};

/// The project's reviews, newest first, with their comments, see
/// `reviews::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Vec<ReviewWithComments>>, ApiError> {
    Ok(Json(reviews::list(&deployment, &user, project_id).await?))
}

/// The reviews of the project's plan, newest first, with their comments,
/// see `reviews::list_in_plan`.
pub async fn list_in_plan(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path((project_id, plan)): Path<(Uuid, String)>,
) -> Result<Json<Vec<ReviewWithComments>>, ApiError> {
    Ok(Json(
        reviews::list_in_plan(&deployment, &user, project_id, &plan).await?,
    ))
}

/// One review, with its comments, see `reviews::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ReviewWithComments>, ApiError> {
    Ok(Json(reviews::get(&deployment, &user, id).await?))
}

/// Sends the draft review to a new agent, see `reviews::submit`.
pub async fn submit(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
    Json(submit): Json<ReviewSubmit>,
) -> Result<Json<ReviewWithComments>, ApiError> {
    Ok(Json(
        reviews::submit(&deployment, &user, id, &submit).await?,
    ))
}

/// Closes the sent review: resolves its comments and stops its agent, see
/// `reviews::close`. Stopping a terminal takes the bearer token alone.
pub async fn close(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<Json<ReviewWithComments>, ApiError> {
    Ok(Json(reviews::close(&deployment, &user, id).await?))
}
