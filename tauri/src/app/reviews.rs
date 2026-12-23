//! The reviews commands: `app_core::app::reviews` as the pages call it
//! with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::reviews::{self, ReviewSubmit, ReviewWithComments};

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

/// One review, with its comments, see `reviews::get`.
#[tauri::command]
pub async fn reviews_get(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<ReviewWithComments, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews::get(&deployment, &user, id).await?)
}

/// Sends the draft review to a new agent, see `reviews::submit`.
#[tauri::command]
pub async fn reviews_submit(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
    submit: ReviewSubmit,
) -> Result<ReviewWithComments, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews::submit(&deployment, &user, id, &submit).await?)
}
