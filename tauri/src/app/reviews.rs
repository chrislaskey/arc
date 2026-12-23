//! The reviews commands: `app_core::app::reviews` as the pages call it
//! with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::reviews::{self, ReviewWithComments};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The project's reviews, newest first, with their comments, see
/// `reviews::list`.
#[tauri::command]
pub async fn reviews_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<Vec<ReviewWithComments>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews::list(&deployment, &user, project_id).await?)
}
