//! Restart: `app_core::app::quick_agent_terminals`, asked of the server
//! at once.

use tauri::State;

use app_core::app::quick_agent::QuickAgent;
use app_core::app::quick_agent_terminals;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Ends its terminal on the server's machine and starts a new one, see
/// `quick_agent_terminals::create`.
#[tauri::command]
pub async fn quick_agent_terminals_create(
    device: State<'_, DeviceAccounts>,
) -> Result<QuickAgent, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(quick_agent_terminals::create_on_device(&deployment, &transport).await?)
}
