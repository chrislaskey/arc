//! The review comments API: `app_core::app::reviews_comments` as JSON,
//! for the request's user. A device reads a comment here too, before it
//! changes it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::reviews_comments::{self, ReviewCommentNew};
use app_core::data::app_reviews_comments::ReviewComment;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// A comment's new body.
#[derive(Deserialize)]
pub struct ReviewCommentEdit {
    pub body: String,
}

/// Whether a comment is resolved.
#[derive(Deserialize)]
pub struct ReviewCommentResolved {
    pub resolved: bool,
}

/// A new comment in the user's draft review of the project, see
/// `reviews_comments::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
    Json(new): Json<ReviewCommentNew>,
) -> Result<(StatusCode, Json<ReviewComment>), ApiError> {
    let comment = reviews_comments::create(&deployment, &user, project_id, &new).await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

/// One comment, see `reviews_comments::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ReviewComment>, ApiError> {
    Ok(Json(reviews_comments::get(&deployment, &user, id).await?))
}

/// A draft comment's new body, see `reviews_comments::update`.
pub async fn update(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(edit): Json<ReviewCommentEdit>,
) -> Result<Json<ReviewComment>, ApiError> {
    Ok(Json(
        reviews_comments::update(&deployment, &user, id, &edit.body).await?,
    ))
}

/// Deletes a draft comment, see `reviews_comments::delete`.
pub async fn delete(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    reviews_comments::delete(&deployment, &user, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Marks a sent comment resolved or not, see `reviews_comments::resolve`.
pub async fn resolve(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(resolved): Json<ReviewCommentResolved>,
) -> Result<Json<ReviewComment>, ApiError> {
    Ok(Json(
        reviews_comments::resolve(&deployment, &user, id, resolved.resolved).await?,
    ))
}
