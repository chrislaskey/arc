//! Whether `gh` is on the server's machine: `app_core::app::github_cli`
//! as JSON, for the request's user.

use axum::Json;
use axum::extract::State;

use app_core::app::github_cli::{self, GithubCliStatus};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// Whether `gh` is installed, see `github_cli::get`.
pub async fn get(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<GithubCliStatus>, ApiError> {
    Ok(Json(github_cli::get(&deployment, &user).await?))
}
