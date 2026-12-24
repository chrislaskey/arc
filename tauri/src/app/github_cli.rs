//! Whether `gh` is on the server's machine: `app_core::app::github_cli`,
//! asked of the server.

use tauri::State;

use app_core::app::github_cli::{self, GithubCliStatus};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// Whether `gh` is installed on the server, see `github_cli::get`.
#[tauri::command]
pub async fn github_cli_get(
    device: State<'_, DeviceAccounts>,
) -> Result<GithubCliStatus, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(github_cli::get(&deployment, &user).await?)
}
