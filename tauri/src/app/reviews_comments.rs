//! The review comments commands: `app_core::app::reviews_comments` as
//! the pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::reviews_comments::{self, ReviewCommentNew};
use app_core::data::app_reviews_comments::ReviewComment;

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// A new comment in the user's draft review of the project, see
/// `reviews_comments::create`.
#[tauri::command]
pub async fn reviews_comments_create(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    comment: ReviewCommentNew,
) -> Result<ReviewComment, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_comments::create(&deployment, &user, project_id, &comment).await?)
}

/// A draft comment's new body, see `reviews_comments::update`.
#[tauri::command]
pub async fn reviews_comments_update(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
    body: String,
) -> Result<ReviewComment, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_comments::update(&deployment, &user, id, &body).await?)
}

/// Deletes a draft comment, see `reviews_comments::delete`.
#[tauri::command]
pub async fn reviews_comments_delete(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
) -> Result<(), CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_comments::delete(&deployment, &user, id).await?)
}

/// Marks a sent comment resolved or not, see `reviews_comments::resolve`.
#[tauri::command]
pub async fn reviews_comments_resolve(
    device: State<'_, DeviceAccounts>,
    id: Uuid,
    resolved: bool,
) -> Result<ReviewComment, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_comments::resolve(&deployment, &user, id, resolved).await?)
}
