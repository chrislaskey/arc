//! Show terminal: `app_core::app::quick_agent_terminal_windows`, asked
//! of the server at once.

use tauri::State;

use app_core::app::agents_terminal_windows::TerminalWindow;
use app_core::app::quick_agent_terminal_windows;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Brings the Quick Agent's terminal to the front on the server's
/// machine, see `quick_agent_terminal_windows::create`.
#[tauri::command]
pub async fn quick_agent_terminal_windows_create(
    device: State<'_, DeviceAccounts>,
) -> Result<TerminalWindow, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(quick_agent_terminal_windows::create_on_device(&deployment, &transport).await?)
}
