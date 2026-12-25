//! Files pasted, dropped or attached in an agent's prompt:
//! `app_core::app::agents_prompt_files`, asked of the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_prompt_files::{self, PromptFile, PromptFileNew};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Saves the file in the project's artifacts directory on the server's
/// machine, see `agents_prompt_files::create`.
#[tauri::command]
pub async fn agents_prompt_files_create(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
    file: PromptFileNew,
) -> Result<PromptFile, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(agents_prompt_files::create_on_device(&deployment, &transport, agent_id, &file).await?)
}
