//! Review comment records: the `ReviewComment` schema, its baseline
//! validation, and the reads and writes of `app_reviews_comments`. An
//! online table: no device holds it. A comment is seen as its review is.
//! Callers own and commit the transaction. Writes are crate-private:
//! each is an event applied by `app::reviews_comments`.

use std::path::{Component, Path};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::app_sync_changes;
use crate::database::Transaction;
use crate::deployment::Role;

pub const TABLE: &str = "app_reviews_comments";
/// The longest body, in characters.
pub const MAX_BODY_LENGTH: usize = 20_000;

/// A comment on a line, or a range of lines, of a file the project
/// changed. The lines are the file's as it is in the working tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewComment {
    pub id: Uuid,
    pub review_id: Uuid,
    pub project_id: Uuid,
    /// Who wrote it.
    pub user_id: Uuid,
    /// The file, relative to the worktree.
    pub path: String,
    /// The first line, from 1.
    pub line: i32,
    /// The last line: `line` for a comment on one line.
    pub end_line: i32,
    /// The text of `line` when the comment was written, to find the line
    /// again once the code changes.
    pub line_text: String,
    /// The worktree's commit when the comment was written.
    pub commit_sha: String,
    pub body: String,
    /// When the person marked it resolved, once its review was sent.
    pub resolved_at: Option<DateTime<Utc>>,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
    /// When it was deleted; every read skips a deleted comment.
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Why a comment may not be written.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReviewCommentInvalid {
    #[error("a comment needs some text")]
    BlankBody,
    #[error("a comment has {MAX_BODY_LENGTH} characters at most")]
    BodyTooLong,
    #[error("a comment needs a file in the project")]
    PathOutsideWorktree,
    #[error("a comment's lines start at 1, and its last line is not before its first")]
    LinesOutOfOrder,
}

/// A comment that passed validation, which `create` and `update` require.
pub struct AcceptedReviewComment(ReviewComment);

impl AcceptedReviewComment {
    /// Checks the comment, with its body trimmed as it is kept.
    pub fn new(comment: ReviewComment) -> Result<AcceptedReviewComment, ReviewCommentInvalid> {
        let body = checked_body(&comment.body)?;
        if !is_inside_worktree(&comment.path) {
            return Err(ReviewCommentInvalid::PathOutsideWorktree);
        }
        if comment.line < 1 || comment.end_line < comment.line {
            return Err(ReviewCommentInvalid::LinesOutOfOrder);
        }
        Ok(AcceptedReviewComment(ReviewComment { body, ..comment }))
    }

    /// The accepted comment, owned.
    pub fn into_row(self) -> ReviewComment {
        self.0
    }
}

/// The body as it is kept: trimmed, not blank and not too long.
pub fn checked_body(body: &str) -> Result<String, ReviewCommentInvalid> {
    let body = body.trim();
    if body.is_empty() {
        return Err(ReviewCommentInvalid::BlankBody);
    }
    if body.chars().count() > MAX_BODY_LENGTH {
        return Err(ReviewCommentInvalid::BodyTooLong);
    }
    Ok(body.to_string())
}

/// Whether the path names a file under the worktree: relative, and
/// never through `..`.
pub fn is_inside_worktree(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

#[cfg(feature = "postgres")]
mod postgres;
mod sqlite;

macro_rules! query {
    ($tx:expr, $function:ident($($argument:expr),* $(,)?)) => {
        match $tx {
            Transaction::Sqlite(tx) => sqlite::$function(&mut **tx, $($argument),*).await,
            #[cfg(feature = "postgres")]
            Transaction::Postgres(tx) => postgres::$function(&mut **tx, $($argument),*).await,
        }
    };
}

/// The live comments of the project's reviews the user sees, see
/// `app_reviews::list_visible_in_project`, by file, then line.
pub async fn list_visible_in_project(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<ReviewComment>, sqlx::Error> {
    query!(tx, list_visible_in_project(user_id, project_id))
}

/// The live comments of the review, by file, then line.
pub async fn list_in_review(
    tx: &mut Transaction,
    review_id: Uuid,
) -> Result<Vec<ReviewComment>, sqlx::Error> {
    query!(tx, list_in_review(review_id))
}

/// The live comment, if the user sees its review.
pub async fn get_visible(
    tx: &mut Transaction,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<ReviewComment>, sqlx::Error> {
    query!(tx, get_visible(user_id, id))
}

/// The row by its id, whoever sees it, deleted or not.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<ReviewComment>, sqlx::Error> {
    query!(tx, get(id))
}

/// Inserts a new row, and records its change in `app_sync_changes` on
/// the server, for the updates, see `docs/design/updates.md`.
pub(crate) async fn create(
    tx: &mut Transaction,
    role: Role,
    comment: AcceptedReviewComment,
) -> Result<ReviewComment, sqlx::Error> {
    let comment = comment.into_row();
    app_sync_changes::record(tx, role, TABLE, comment.id).await?;
    query!(tx, insert(&comment))?;
    Ok(comment)
}

/// Writes the comment's body, resolved and deleted times, updated time
/// and version over its row, and records its change.
pub(crate) async fn update(
    tx: &mut Transaction,
    role: Role,
    comment: AcceptedReviewComment,
) -> Result<ReviewComment, sqlx::Error> {
    let comment = comment.into_row();
    app_sync_changes::record(tx, role, TABLE, comment.id).await?;
    query!(tx, update(&comment))?;
    Ok(comment)
}

/// Moves the comment to where its line is now: its lines, the line's
/// text and the commit, and records its change. A change the server
/// finds as it applies a message (`app::reviews_messages`), so no event
/// of its own.
pub(crate) async fn update_place(
    tx: &mut Transaction,
    role: Role,
    comment: AcceptedReviewComment,
) -> Result<ReviewComment, sqlx::Error> {
    let comment = comment.into_row();
    app_sync_changes::record(tx, role, TABLE, comment.id).await?;
    query!(tx, update_place(&comment))?;
    Ok(comment)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment() -> ReviewComment {
        let now = Utc::now();
        ReviewComment {
            id: Uuid::now_v7(),
            review_id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            path: "core/src/app/agents_prompts.rs".to_string(),
            line: 14,
            end_line: 14,
            line_text: "    let text = prompt.replace('\\r', \"\");".to_string(),
            commit_sha: "a367a9e".to_string(),
            body: " Should this also normalise \\r\\n? ".to_string(),
            resolved_at: None,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    #[test]
    fn reviews_comments_accepted_trims_the_body() {
        let accepted = AcceptedReviewComment::new(comment())
            .expect("accepted")
            .into_row();
        assert_eq!(accepted.body, "Should this also normalise \\r\\n?");
    }

    #[test]
    fn reviews_comments_accepted_refuses_a_blank_body_a_path_outside_and_lines_out_of_order() {
        let blank = ReviewComment {
            body: " ".to_string(),
            ..comment()
        };
        assert_eq!(
            AcceptedReviewComment::new(blank).err(),
            Some(ReviewCommentInvalid::BlankBody)
        );
        for path in ["", "/etc/passwd", "../secrets.txt", "core/../../x"] {
            let outside = ReviewComment {
                path: path.to_string(),
                ..comment()
            };
            assert_eq!(
                AcceptedReviewComment::new(outside).err(),
                Some(ReviewCommentInvalid::PathOutsideWorktree),
                "{path}"
            );
        }
        let backwards = ReviewComment {
            line: 14,
            end_line: 12,
            ..comment()
        };
        assert_eq!(
            AcceptedReviewComment::new(backwards).err(),
            Some(ReviewCommentInvalid::LinesOutOfOrder)
        );
    }
}
