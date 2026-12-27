//! Open in vim: `app_core::app::plans_editor_windows`, which opens a
//! window on the server's machine, so it takes the bearer token alone.

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use uuid::Uuid;

use app_core::app::plans_editor_windows::{self, EditorWindow};
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// The file to open, by its path from the plan's folder.
#[derive(Deserialize)]
pub struct EditorWindowNew {
    pub path: String,
}

/// Opens a file of the plan in vim, in a new Rex window, see
/// `plans_editor_windows::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path((id, plan)): Path<(Uuid, String)>,
    Json(new): Json<EditorWindowNew>,
) -> Result<Json<EditorWindow>, ApiError> {
    Ok(Json(
        plans_editor_windows::create(&deployment, &user, id, &plan, &new.path).await?,
    ))
}
