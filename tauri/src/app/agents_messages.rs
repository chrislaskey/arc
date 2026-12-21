//! An agent's messages commands: `app_core::app::agents_messages` as the
//! pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_messages::{self, AgentMessages};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The agent's status and messages, see `agents_messages::list`.
#[tauri::command]
pub async fn agents_messages_list(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
) -> Result<AgentMessages, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents_messages::list(&deployment, &user, agent_id).await?)
}
