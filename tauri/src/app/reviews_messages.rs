//! The review messages commands: `app_core::app::reviews_messages` as
//! the pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::reviews_messages::{self, ReviewMessageNew};
use app_core::data::app_reviews_messages::ReviewMessage;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// A reply to a comment, or a message about the whole review, sent to
/// its agent, see `reviews_messages::create`.
#[tauri::command]
pub async fn reviews_messages_create(
    device: State<'_, DeviceAccounts>,
    review_id: Uuid,
    message: ReviewMessageNew,
) -> Result<ReviewMessage, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_messages::create(&deployment, &user, review_id, &message).await?)
}
