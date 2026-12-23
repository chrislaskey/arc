//! The reviews API: `app_core::app::reviews` as JSON, for the request's
//! user. A device reads reviews here too.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use app_core::app::reviews::{self, ReviewWithComments};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// The project's reviews, newest first, with their comments, see
/// `reviews::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Vec<ReviewWithComments>>, ApiError> {
    Ok(Json(reviews::list(&deployment, &user, project_id).await?))
}
