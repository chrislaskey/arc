//! Open in vim: `app_core::app::plans_editor_windows`, asked of the
//! server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::plans_editor_windows::{self, EditorWindow};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Opens a file of the plan in vim, in a new Rex window on the server's
/// machine, see `plans_editor_windows::create`.
#[tauri::command]
pub async fn plans_editor_windows_create(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    plan: String,
    path: String,
) -> Result<EditorWindow, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(
        plans_editor_windows::create_on_device(&deployment, &transport, project_id, &plan, &path)
            .await?,
    )
}
