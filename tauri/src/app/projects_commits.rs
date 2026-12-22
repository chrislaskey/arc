//! Commits of a project's worktree: `app_core::app::projects_commits`,
//! asked of the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::projects_commits::{self, CommitCreated, CommitNew};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Commits every change in the project's worktree on the server's
/// machine, see `projects_commits::create`.
#[tauri::command]
pub async fn projects_commits_create(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    commit: CommitNew,
) -> Result<CommitCreated, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(projects_commits::create_on_device(&deployment, &transport, project_id, &commit).await?)
}
