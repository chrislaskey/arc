//! A project's plans commands: `app_core::app::plans` as the pages call
//! it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::plans::{self, Plan, PlansList};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's plans, the last changed first, see `plans::list`.
#[tauri::command]
pub async fn plans_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<PlansList, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(plans::list(&deployment, &user, project_id).await?)
}

/// A plan's plan.md as lines, with its open lines, see `plans::get`.
#[tauri::command]
pub async fn plans_get(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    plan: String,
) -> Result<Plan, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(plans::get(&deployment, &user, project_id, &plan).await?)
}
