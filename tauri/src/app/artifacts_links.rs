//! Links to a project's artifacts: `app_core::app::artifacts_links`,
//! asked of the server at once. The server answers a path; the page
//! needs the whole address, beside the server's other pages, so the
//! `<img>` and `<iframe>` of the app reach the server.

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use app_core::app::artifacts_links::{self, ArtifactsLink};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::server_urls;

/// A link to the project's artifacts, with the server's address, see
/// `artifacts_links::create`.
#[tauri::command]
pub async fn artifacts_links_create(
    app: AppHandle,
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<ArtifactsLink, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    let link = artifacts_links::create_on_device(&deployment, &transport, project_id).await?;
    let server = device.active_or_default_server().await?;
    let url = server_urls::browser_page_url(&app, &server, &link.url)?;
    Ok(ArtifactsLink { url, ..link })
}

/// Opens an artifact's link in the system browser.
#[tauri::command]
pub async fn artifacts_links_open(app: AppHandle, url: String) -> Result<(), CommandError> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(CommandError::from("not an artifact's link".to_string()));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| format!("could not open the browser: {error}"))?;
    Ok(())
}
