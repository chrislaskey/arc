//! Continue: `app_core::app::agents_terminals`, asked of the server at
//! once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_terminals;
use app_core::data::app_agents::Agent;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Starts a new terminal for the stopped agent on the server's machine,
/// resuming its session, see `agents_terminals::create`.
#[tauri::command]
pub async fn agents_terminals_create(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
) -> Result<Agent, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(agents_terminals::create_on_device(&deployment, &transport, agent_id).await?)
}
