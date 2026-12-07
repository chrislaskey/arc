//! The ways to log in of the signed-in user, Apple's, Google's and
//! GitHub's: listed and disconnected, kept by the server, so only when
//! online. Connecting one happens on the web, where the browser is
//! signed in, see `docs/design/accounts-sign-in-providers.md`.

use tauri::State;
use uuid::Uuid;

use app_core::accounts::identities;
use app_core::data::accounts_users_identities::Identity;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// The signed-in user's identities, asked of the server.
#[tauri::command]
pub async fn accounts_identities_list(
    device: State<'_, DeviceAccounts>,
) -> Result<Vec<Identity>, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(identities::list_on_device(&deployment, &transport).await?)
}

/// One of the signed-in user's identities, disconnected on the server.
#[tauri::command]
pub async fn accounts_identities_delete(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<Identity, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(identities::delete_on_device(&deployment, &transport, id).await?)
}
