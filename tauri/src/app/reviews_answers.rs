//! The review answers commands: `app_core::app::reviews_answers` as the
//! pages call it with `invoke`. Each asks the server at once.

use tauri::State;
use uuid::Uuid;

use app_core::app::reviews_answers::{self, ReviewAnswers};

use crate::command_error::CommandError;
use crate::device_accounts::DeviceAccounts;
use crate::user_auth::signed_in;

/// The answers of the project's sent reviews with an open comment, see
/// `reviews_answers::list`.
#[tauri::command]
pub async fn reviews_answers_list(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
) -> Result<Vec<ReviewAnswers>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_answers::list(&deployment, &user, project_id).await?)
}

/// The answers of the sent reviews of the project's plan with an open
/// comment, see `reviews_answers::list_in_plan`.
#[tauri::command]
pub async fn reviews_answers_list_in_plan(
    device: State<'_, DeviceAccounts>,
    project_id: Uuid,
    plan: String,
) -> Result<Vec<ReviewAnswers>, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_answers::list_in_plan(&deployment, &user, project_id, &plan).await?)
}

/// One sent review's answers, see `reviews_answers::get`.
#[tauri::command]
pub async fn reviews_answers_get(
    device: State<'_, DeviceAccounts>,
    review_id: Uuid,
) -> Result<ReviewAnswers, CommandError> {
    let (deployment, user) = signed_in(&device).await?;
    Ok(reviews_answers::get(&deployment, &user, review_id).await?)
}
