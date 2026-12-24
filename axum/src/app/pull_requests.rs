//! New project from a pull request: `app_core::app::pull_requests` as
//! JSON, for the request's user. Fetching runs git and `gh` on the
//! server, and creating makes worktrees, so they take the bearer token
//! alone: a page open in a signed-in browser can't reach them.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::pull_requests::{
    self, PullRequestFetch, PullRequestFetched, PullRequestProject, PullRequestProjectsNew,
    PullRequestStack, RepositoryMatch,
};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::{CurrentUser, CurrentUserFromBearerToken};

/// What a match asks: the community whose settings list the
/// repositories, and the pasted link.
#[derive(Deserialize)]
pub struct RepositoryMatchQuery {
    pub community_id: Uuid,
    pub url: String,
}

/// The link read, and the listed repository it belongs to, see
/// `pull_requests::match_repository`.
pub async fn match_repository(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<RepositoryMatchQuery>,
) -> Result<Json<RepositoryMatch>, ApiError> {
    Ok(Json(
        pull_requests::match_repository(&deployment, &user, query.community_id, &query.url).await?,
    ))
}

/// The pull request read and its branches fetched, see
/// `pull_requests::fetch`.
pub async fn fetch(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(fetch): Json<PullRequestFetch>,
) -> Result<Json<PullRequestFetched>, ApiError> {
    Ok(Json(
        pull_requests::fetch(&deployment, &user, &fetch).await?,
    ))
}

/// The pull request's stack and its branches fetched, see
/// `pull_requests::fetch_stack`.
pub async fn fetch_stack(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(fetch): Json<PullRequestFetch>,
) -> Result<Json<PullRequestStack>, ApiError> {
    Ok(Json(
        pull_requests::fetch_stack(&deployment, &user, &fetch).await?,
    ))
}

/// A project for each open pull request, see
/// `pull_requests::create_projects`.
pub async fn create_projects(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Json(new): Json<PullRequestProjectsNew>,
) -> Result<(StatusCode, Json<Vec<PullRequestProject>>), ApiError> {
    let made = pull_requests::create_projects(&deployment, &user, &new).await?;
    Ok((StatusCode::CREATED, Json(made)))
}
