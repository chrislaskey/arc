//! The Quick Agent's settings: `app_core::app::quick_agent`, asked of the
//! server at once.

use tauri::State;

use app_core::app::quick_agent::{self, QuickAgent, QuickAgentSettings};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// Its settings and status, see `quick_agent::get`.
#[tauri::command]
pub async fn quick_agent_get(
    device: State<'_, DeviceAccounts>,
) -> Result<QuickAgent, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(quick_agent::get(&deployment, &user).await?)
}

/// Saves its settings on the server, see `quick_agent::update`.
#[tauri::command]
pub async fn quick_agent_update(
    device: State<'_, DeviceAccounts>,
    settings: QuickAgentSettings,
) -> Result<QuickAgent, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(quick_agent::update_on_device(&deployment, &transport, &settings).await?)
}
