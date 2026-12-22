//! Rebases of a project's branch: `app_core::app::projects_rebases`,
//! asked of the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::projects_rebases::{self, RebaseCreated};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Rebases the project's branch onto its base branch on the server's
/// machine, see `projects_rebases::create`.
#[tauri::command]
pub async fn projects_rebases_create(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<RebaseCreated, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(projects_rebases::create_on_device(&deployment, &transport, project_id).await?)
}
