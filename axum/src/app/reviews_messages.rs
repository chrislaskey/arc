//! The review messages API: `app_core::app::reviews_messages` as JSON,
//! for the request's user. A message is typed into the review's agent's
//! terminal on the server, so it takes the bearer token alone, as an
//! agent's prompts do: a page open in a signed-in browser can't reach it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use app_core::app::reviews_messages::{self, ReviewMessageNew};
use app_core::data::app_reviews_messages::ReviewMessage;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// A reply to a comment, or a message about the whole review, sent to
/// its agent, see `reviews_messages::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(review_id): Path<Uuid>,
    Json(new): Json<ReviewMessageNew>,
) -> Result<(StatusCode, Json<ReviewMessage>), ApiError> {
    let message = reviews_messages::create(&deployment, &user, review_id, &new).await?;
    Ok((StatusCode::CREATED, Json(message)))
}
