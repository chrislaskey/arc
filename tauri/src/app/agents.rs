//! The agents commands: `app_core::app::agents` as the pages call it
//! with `invoke`, for the user signed in on this device. Agents are
//! online: each command asks the server at once, and nothing is queued,
//! see `docs/design/sync-modes.md`.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents::{self, AgentNew};
use app_core::data::app_agents::{Agent, AgentTerminal};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's agents, newest first, see `agents::list`.
#[tauri::command]
pub async fn agents_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<Vec<Agent>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents::list(&deployment, &user, project_id).await?)
}

/// One agent, see `agents::get`.
#[tauri::command]
pub async fn agents_get(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<Agent, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents::get(&deployment, &user, id).await?)
}

/// Stops the agent: ends its terminal on the server's machine and
/// deletes it, see `agents::delete`.
#[tauri::command]
pub async fn agents_delete(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<(), CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents::delete(&deployment, &user, id).await?)
}

/// The terminals agents can start in on the server, Rex first when it
/// is installed there, see `agents::terminals_list`.
#[tauri::command]
pub async fn agents_terminals_list(
    device: State<'_, DeviceAccounts>,
) -> Result<Vec<AgentTerminal>, CommandError> {
    let (deployment, _user) = signed_in(&device).await?;
    Ok(agents::terminals_list(&deployment).await?)
}

/// A new agent in the project's worktree, its terminal started on the
/// server's machine, see `agents::create`.
#[tauri::command]
pub async fn agents_create(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    agent: AgentNew,
) -> Result<Agent, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(agents::create(&deployment, &user, project_id, &agent).await?)
}
