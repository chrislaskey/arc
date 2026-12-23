//! Reviews: comments on lines of a project's code, sent together to an
//! agent of their own, see `docs/suggestions/arc-code-reviews.md`. An
//! online table, as projects are: the server holds it, so a device asks
//! it for every read and write. A review is a draft until it is
//! submitted; a person's first comment in a project makes their draft,
//! see `app::reviews_comments`.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::app::users::UserError;
use crate::data::app_reviews::{self, Review, ReviewInvalid};
use crate::data::app_reviews_comments::{self, ReviewComment, ReviewCommentInvalid};
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::git_diffs::GitDiffError;
use crate::sync::online_reads::{self, OnlineReadError};
use crate::sync::online_writes::OnlineWriteError;

/// A review with its live comments, by file, then line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewWithComments {
    pub review: Review,
    pub comments: Vec<ReviewComment>,
}

#[derive(Debug, Error)]
pub enum ReviewError {
    #[error("review {id} not found")]
    NotFound { id: Uuid },
    #[error("comment {id} not found")]
    CommentNotFound { id: Uuid },
    #[error("the project was not found")]
    ProjectNotFound,
    #[error("the project is not active, so it has no code to comment on")]
    ProjectNotActive,
    #[error("the file is not one the project changed")]
    PathNotChanged,
    #[error("the file has no line {0}")]
    LineMissing(i32),
    #[error("only the comment's writer may change it")]
    NotOwner,
    #[error("the review was sent, so its comments can't be changed")]
    ReviewSubmitted,
    #[error("the review is a draft, so its comments can't be resolved yet")]
    ReviewNotSubmitted,
    #[error(transparent)]
    Validation(#[from] ReviewInvalid),
    #[error(transparent)]
    CommentValidation(#[from] ReviewCommentInvalid),
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the change was refused: {0}")]
    Rejected(String),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    OnlineWrite(OnlineWriteError),
    #[error(transparent)]
    Record(#[from] crate::sync::events::RecordError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Where a refusal from git starts its reason.
pub(crate) const GIT_REFUSAL: &str = "git: ";

/// A refusal by its reason, as the server answers it.
pub(crate) fn refused(reason: String) -> ReviewError {
    if let Some(error) = reason.strip_prefix(GIT_REFUSAL) {
        return ReviewError::Git(error.to_string());
    }
    if let Some(error) = reason.strip_prefix("invalid: ") {
        return ReviewError::Invalid(error.to_string());
    }
    if let Some(line) = reason.strip_prefix("line_missing: ") {
        return ReviewError::LineMissing(line.parse().unwrap_or_default());
    }
    match reason.as_str() {
        "project_not_found" => ReviewError::ProjectNotFound,
        "project_not_active" => ReviewError::ProjectNotActive,
        "path_not_changed" => ReviewError::PathNotChanged,
        "not_owner" => ReviewError::NotOwner,
        "review_submitted" => ReviewError::ReviewSubmitted,
        "review_not_submitted" => ReviewError::ReviewNotSubmitted,
        _ => ReviewError::Rejected(reason),
    }
}

impl From<OnlineWriteError> for ReviewError {
    fn from(error: OnlineWriteError) -> ReviewError {
        match error {
            OnlineWriteError::Rejected(reason) => refused(reason),
            error => ReviewError::OnlineWrite(error),
        }
    }
}

impl From<serde_json::Error> for ReviewError {
    fn from(error: serde_json::Error) -> ReviewError {
        ReviewError::Invalid(error.to_string())
    }
}

impl From<GitDiffError> for ReviewError {
    fn from(error: GitDiffError) -> ReviewError {
        ReviewError::Git(error.to_string())
    }
}

/// The project's reviews the user sees, newest first, each with its
/// comments: every submitted review, and the user's own draft.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Vec<ReviewWithComments>, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/reviews");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let reviews = app_reviews::list_visible_in_project(&mut tx, user.id, project_id).await?;
    let comments =
        app_reviews_comments::list_visible_in_project(&mut tx, user.id, project_id).await?;
    tx.commit().await?;
    Ok(with_comments(reviews, comments))
}

/// Each review with its own comments, in the order given.
fn with_comments(reviews: Vec<Review>, comments: Vec<ReviewComment>) -> Vec<ReviewWithComments> {
    reviews
        .into_iter()
        .map(|review| {
            let comments = comments
                .iter()
                .filter(|comment| comment.review_id == review.id)
                .cloned()
                .collect();
            ReviewWithComments { review, comments }
        })
        .collect()
}
