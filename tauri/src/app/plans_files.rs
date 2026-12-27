//! A plan's files commands: `app_core::app::plans_files` as the pages
//! call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::plans_files::{self, PlanFile};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// A file of a plan, as lines, by its path from the plan's folder, see
/// `plans_files::get`.
#[tauri::command]
pub async fn plans_files_get(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    plan: String,
    path: String,
) -> Result<PlanFile, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(plans_files::get(&deployment, &user, project_id, &plan, &path).await?)
}
