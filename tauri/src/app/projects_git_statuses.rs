//! A project's git status command: `app_core::app::projects_git_statuses`
//! as the pages call it with `invoke`. It asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::projects_git_statuses::{self, ProjectGitStatus};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's worktree's git status, see `projects_git_statuses::get`.
#[tauri::command]
pub async fn projects_git_statuses_get(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<Option<ProjectGitStatus>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(projects_git_statuses::get(&deployment, &user, project_id).await?)
}
