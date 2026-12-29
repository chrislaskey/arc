//! A project's code changes commands: `app_core::app::code_changes` as
//! the pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::code_changes::{self, CodeChanges, FileChange};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's changes against its base branch, see `code_changes::list`.
#[tauri::command]
pub async fn code_changes_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<CodeChanges, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(code_changes::list(&deployment, &user, project_id).await?)
}

/// One changed file with every line, see `code_changes::get`.
#[tauri::command]
pub async fn code_changes_get(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    path: String,
) -> Result<FileChange, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(code_changes::get(&deployment, &user, project_id, &path).await?)
}
