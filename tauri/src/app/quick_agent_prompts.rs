//! Prompts sent to the Quick Agent: `app_core::app::quick_agent_prompts`,
//! asked of the server at once.

use tauri::State;

use app_core::app::agents_prompts::PromptNew;
use app_core::app::quick_agent_prompts;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Types the prompt into its terminal on the server's machine, see
/// `quick_agent_prompts::create`.
#[tauri::command]
pub async fn quick_agent_prompts_create(
    device: State<'_, DeviceAccounts>,
    prompt: PromptNew,
) -> Result<(), CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(quick_agent_prompts::create_on_device(&deployment, &transport, &prompt).await?)
}
