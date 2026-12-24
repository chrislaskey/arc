//! New project from a pull request: `app_core::app::pull_requests` as
//! the pages call it with `invoke`, for the user signed in on this
//! device. Each command asks the server at once, whose disk the
//! repositories are on.

use tauri::{AppHandle, State};
use uuid::Uuid;

use app_core::app::pull_requests::{
    self, PullRequestFetch, PullRequestFetched, PullRequestProject, PullRequestProjectsNew,
    PullRequestStack, RepositoryMatch,
};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::sync;
use crate::user_auth::signed_in;

/// The link read, and the listed repository it belongs to, see
/// `pull_requests::match_repository`.
#[tauri::command]
pub async fn pull_requests_match_repository(
    device: State<'_, DeviceAccounts>,
    community_id: Uuid,
    url: String,
) -> Result<RepositoryMatch, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(pull_requests::match_repository(&deployment, &user, community_id, &url).await?)
}

/// The pull request read and its branches fetched on the server's
/// machine, see `pull_requests::fetch`.
#[tauri::command]
pub async fn pull_requests_fetch(
    device: State<'_, DeviceAccounts>,
    fetch: PullRequestFetch,
) -> Result<PullRequestFetched, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(pull_requests::fetch_on_device(&deployment, &transport, &fetch).await?)
}

/// The pull request's stack and its branches fetched on the server's
/// machine, see `pull_requests::fetch_stack`.
#[tauri::command]
pub async fn pull_requests_fetch_stack(
    device: State<'_, DeviceAccounts>,
    fetch: PullRequestFetch,
) -> Result<PullRequestStack, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(pull_requests::fetch_stack_on_device(&deployment, &transport, &fetch).await?)
}

/// A project for each open pull request, made on the server's machine,
/// see `pull_requests::create_projects`. Syncs first what waits, as
/// `projects_create` does.
#[tauri::command]
pub async fn pull_requests_create_projects(
    app: AppHandle,
    device: State<'_, DeviceAccounts>,
    projects: PullRequestProjectsNew,
) -> Result<Vec<PullRequestProject>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    sync::run_when_pending(&app, &deployment).await;
    Ok(pull_requests::create_projects(&deployment, &user, &projects).await?)
}
