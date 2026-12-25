//! A project's artifacts commands: `app_core::app::artifacts` as the
//! pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::artifacts::{self, Artifact, ArtifactsList};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's artifacts, newest first, see `artifacts::list`.
#[tauri::command]
pub async fn artifacts_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<ArtifactsList, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(artifacts::list(&deployment, &user, project_id).await?)
}

/// One artifact, by its path from the directory, see `artifacts::get`.
#[tauri::command]
pub async fn artifacts_get(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    path: String,
) -> Result<Artifact, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(artifacts::get(&deployment, &user, project_id, &path).await?)
}
