//! Images pasted into an agent's prompt:
//! `app_core::app::agents_prompt_images`, asked of the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::agents_prompt_images::{self, PromptImage, PromptImageNew};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;

/// Saves the image in the project's artifacts directory on the server's
/// machine, see `agents_prompt_images::create`.
#[tauri::command]
pub async fn agents_prompt_images_create(
    device: State<'_, DeviceAccounts>,
    agent_id: Uuid,
    image: PromptImageNew,
) -> Result<PromptImage, CommandError> {
    let (deployment, transport) = device.active_with_transport().await?;
    Ok(agents_prompt_images::create_on_device(&deployment, &transport, agent_id, &image).await?)
}
