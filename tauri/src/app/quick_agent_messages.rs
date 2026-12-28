//! The Quick Agent's messages: `app_core::app::quick_agent_messages`,
//! asked of the server at once.

use tauri::State;

use app_core::app::agents_messages::AgentMessages;
use app_core::app::quick_agent_messages;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// Its status and messages, see `quick_agent_messages::list`.
#[tauri::command]
pub async fn quick_agent_messages_list(
    device: State<'_, DeviceAccounts>,
) -> Result<AgentMessages, CommandError> {
    let (deployment, _user) = signed_in(&device).await?;
    Ok(quick_agent_messages::list_on_device(&deployment).await?)
}
