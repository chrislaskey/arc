//! The projects commands: `app_core::app::projects` as the pages call it
//! with `invoke`, for the user signed in on this device. Projects are
//! online: each command asks the server at once, and nothing is queued,
//! see `docs/design/sync-modes.md`.

use tauri::{AppHandle, State};
use uuid::Uuid;

use app_core::app::projects::{self, ProjectNew};
use app_core::data::app_projects::Project;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::sync;
use crate::user_auth::signed_in;

/// The community's projects, newest first, see `projects::list`.
#[tauri::command]
pub async fn projects_list(
    device: State<'_, DeviceAccounts>,
    community_id: Uuid,
) -> Result<Vec<Project>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(projects::list(&deployment, &user, community_id).await?)
}

/// One project, see `projects::get`.
#[tauri::command]
pub async fn projects_get(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<Project, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(projects::get(&deployment, &user, id).await?)
}

/// A new project and its worktree, made on the server's machine, see
/// `projects::create`. Syncs first what waits, so the server has the
/// community's settings changed offline, perhaps.
#[tauri::command]
pub async fn projects_create(
    app: AppHandle,
    device: State<'_, DeviceAccounts>,
    project: ProjectNew,
) -> Result<Project, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    sync::run_when_pending(&app, &deployment).await;
    Ok(projects::create(&deployment, &user, &project).await?)
}

/// Merges the project into its base branch on the server's machine, see
/// `projects::merge`.
#[tauri::command]
pub async fn projects_merge(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<Project, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(projects::merge(&deployment, &user, id).await?)
}

/// Removes the project's worktree on the server's machine and keeps its
/// branch, see `projects::close`.
#[tauri::command]
pub async fn projects_close(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<Project, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(projects::close(&deployment, &user, id).await?)
}
