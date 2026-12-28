//! Files pasted, dropped or attached in a prompt to the Quick Agent:
//! `app_core::app::quick_agent_prompt_files`, asked of the server at
//! once.

use tauri::State;

use app_core::app::agents_prompt_files::{PromptFile, PromptFileNew};
use app_core::app::quick_agent_prompt_files;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Saves the file in its files directory on the server's machine, see
/// `quick_agent_prompt_files::create`.
#[tauri::command]
pub async fn quick_agent_prompt_files_create(
    device: State<'_, DeviceAccounts>,
    file: PromptFileNew,
) -> Result<PromptFile, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(quick_agent_prompt_files::create_on_device(&deployment, &transport, &file).await?)
}
