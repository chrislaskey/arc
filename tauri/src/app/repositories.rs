//! The repositories commands: `app_core::app::repositories` as the pages
//! call it with `invoke`, for the user signed in on this device.

use tauri::State;
use uuid::Uuid;

use app_core::app::repositories::{self, RepositoriesList};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The repositories New project offers, see `repositories::list`.
#[tauri::command]
pub async fn repositories_list(
    device: State<'_, DeviceAccounts>,
    community_id: Uuid,
) -> Result<RepositoriesList, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(repositories::list(&deployment, &user, community_id).await?)
}
