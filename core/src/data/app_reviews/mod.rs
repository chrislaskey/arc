//! Review records: the `Review` schema, its baseline validation, and the
//! reads and writes of `app_reviews`. An online table: no device holds
//! it. A review is in a project, of its code or of one of its plans; the live members of the project's
//! community see the submitted reviews, and each person their own draft.
//! Callers own and commit the transaction. Writes are crate-private:
//! each is part of an event applied by `app::reviews_comments` or
//! `app::reviews`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::app_sync_changes;
use crate::database::Transaction;
use crate::deployment::Role;

pub const TABLE: &str = "app_reviews";
/// The longest note, in characters.
pub const MAX_NOTE_LENGTH: usize = 20_000;

/// Comments on lines of a project's code, sent together to an agent of
/// their own. A draft until it is submitted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub id: Uuid,
    pub project_id: Uuid,
    /// Who wrote it.
    pub user_id: Uuid,
    /// 1, 2, 3 in its project, shown as `Review 3`.
    pub number: i32,
    /// What the person said about the whole review when submitting it.
    pub note: String,
    /// The plan's folder name, for a review of a plan's files; none for a
    /// review of the code.
    #[serde(default)]
    pub plan: Option<String>,
    /// The agent that answers it, once submitted.
    pub agent_id: Option<Uuid>,
    /// When it was sent to its agent; none while it is a draft.
    pub submitted_at: Option<DateTime<Utc>>,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
    /// When it was deleted; every read skips a deleted review.
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Why a review may not be written.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReviewInvalid {
    #[error("a review's number starts at 1")]
    NumberBelowOne,
    #[error("a review's note has {MAX_NOTE_LENGTH} characters at most")]
    NoteTooLong,
}

/// A review that passed validation, which `create` requires.
pub struct AcceptedReview(Review);

impl AcceptedReview {
    /// Checks the review, with its note trimmed as it is kept.
    pub fn new(review: Review) -> Result<AcceptedReview, ReviewInvalid> {
        if review.number < 1 {
            return Err(ReviewInvalid::NumberBelowOne);
        }
        let note = checked_note(&review.note)?;
        Ok(AcceptedReview(Review { note, ..review }))
    }

    /// The accepted review, owned.
    pub fn into_row(self) -> Review {
        self.0
    }
}

/// The note as it is kept: trimmed and not too long. It may be blank.
pub fn checked_note(note: &str) -> Result<String, ReviewInvalid> {
    let note = note.trim();
    if note.chars().count() > MAX_NOTE_LENGTH {
        return Err(ReviewInvalid::NoteTooLong);
    }
    Ok(note.to_string())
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

/// The project's live reviews of its code the user sees, newest first:
/// every submitted one, and their own draft, when the user is a live
/// member of the project's community.
pub async fn list_visible_in_project(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<Review>, sqlx::Error> {
    query!(tx, list_visible_in_project(user_id, project_id))
}

/// The live reviews of the project's plan `plan` the user sees, newest
/// first, as `list_visible_in_project`.
pub async fn list_visible_in_plan(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
    plan: &str,
) -> Result<Vec<Review>, sqlx::Error> {
    query!(tx, list_visible_in_plan(user_id, project_id, plan))
}

/// The live review, if the user sees it, as `list_visible_in_project`.
pub async fn get_visible(
    tx: &mut Transaction,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Review>, sqlx::Error> {
    query!(tx, get_visible(user_id, id))
}

/// The row by its id, whoever sees it, deleted or not.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<Review>, sqlx::Error> {
    query!(tx, get(id))
}

/// The user's live draft review of the project's code, if they have one.
pub async fn get_draft(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Option<Review>, sqlx::Error> {
    query!(tx, get_draft(user_id, project_id))
}

/// The user's live draft review of the project's plan `plan`, if they
/// have one.
pub async fn get_plan_draft(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
    plan: &str,
) -> Result<Option<Review>, sqlx::Error> {
    query!(tx, get_plan_draft(user_id, project_id, plan))
}

/// The number the project's next review takes, of its code or a plan: one past its highest,
/// deleted reviews included, so a number is never used twice.
pub async fn next_number(tx: &mut Transaction, project_id: Uuid) -> Result<i32, sqlx::Error> {
    query!(tx, next_number(project_id))
}

/// Inserts a new row, and records its change in `app_sync_changes` on
/// the server, for the updates, see `docs/design/updates.md`.
pub(crate) async fn create(
    tx: &mut Transaction,
    role: Role,
    review: AcceptedReview,
) -> Result<Review, sqlx::Error> {
    let review = review.into_row();
    app_sync_changes::record(tx, role, TABLE, review.id).await?;
    query!(tx, insert(&review))?;
    Ok(review)
}

/// Marks the draft submitted: its note, its agent and when, and records
/// its change in `app_sync_changes` on the server. Answers the row as it
/// now is.
pub(crate) async fn update_submitted(
    tx: &mut Transaction,
    role: Role,
    id: Uuid,
    note: &str,
    agent_id: Uuid,
    submitted_at: DateTime<Utc>,
) -> Result<Review, sqlx::Error> {
    app_sync_changes::record(tx, role, TABLE, id).await?;
    query!(
        tx,
        update_submitted(id, note, agent_id, submitted_at, Utc::now())
    )?;
    get(tx, id).await?.ok_or(sqlx::Error::RowNotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review() -> Review {
        let now = Utc::now();
        Review {
            id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            number: 1,
            note: " First pass ".to_string(),
            plan: None,
            agent_id: None,
            submitted_at: None,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    #[test]
    fn reviews_accepted_trims_the_note() {
        let accepted = AcceptedReview::new(review()).expect("accepted").into_row();
        assert_eq!(accepted.note, "First pass");
    }

    #[test]
    fn reviews_accepted_refuses_a_number_below_one_and_a_long_note() {
        let zero = Review {
            number: 0,
            ..review()
        };
        assert_eq!(
            AcceptedReview::new(zero).err(),
            Some(ReviewInvalid::NumberBelowOne)
        );
        let long = Review {
            note: "a".repeat(MAX_NOTE_LENGTH + 1),
            ..review()
        };
        assert_eq!(
            AcceptedReview::new(long).err(),
            Some(ReviewInvalid::NoteTooLong)
        );
    }
}
