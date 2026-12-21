//! The agents' live status commands: `app_core::app::agents_statuses`
//! as the pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_statuses::{self, AgentLiveStatus};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The live status of each of the project's agents, see
/// `agents_statuses::list`.
#[tauri::command]
pub async fn agents_statuses_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<Vec<AgentLiveStatus>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents_statuses::list(&deployment, &user, project_id).await?)
}
