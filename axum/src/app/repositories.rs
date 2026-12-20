//! The repositories API: `app_core::app::repositories` as JSON, for the
//! request's user.

use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::repositories::{self, RepositoriesList};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUser;

/// What a list asks: the community whose settings list the directories.
#[derive(Deserialize)]
pub struct RepositoriesListQuery {
    pub community_id: Uuid,
}

/// The repositories New project offers, see `repositories::list`.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<RepositoriesListQuery>,
) -> Result<Json<RepositoriesList>, ApiError> {
    Ok(Json(
        repositories::list(&deployment, &user, query.community_id).await?,
    ))
}
