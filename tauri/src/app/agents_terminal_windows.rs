//! Show in terminal: `app_core::app::agents_terminal_windows`, asked of
//! the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_terminal_windows::{self, TerminalWindow};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Brings the agent's terminal to the front on the server's machine, see
/// `agents_terminal_windows::create`.
#[tauri::command]
pub async fn agents_terminal_windows_create(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
) -> Result<TerminalWindow, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(agents_terminal_windows::create_on_device(&deployment, &transport, agent_id).await?)
}
