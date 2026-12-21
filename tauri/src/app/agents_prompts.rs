//! Prompts sent to an agent: `app_core::app::agents_prompts`, asked of
//! the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_prompts::{self, PromptNew};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Types the prompt into the agent's terminal on the server's machine,
/// see `agents_prompts::create`.
#[tauri::command]
pub async fn agents_prompts_create(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
    prompt: PromptNew,
) -> Result<(), CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(agents_prompts::create_on_device(&deployment, &transport, agent_id, &prompt).await?)
}
