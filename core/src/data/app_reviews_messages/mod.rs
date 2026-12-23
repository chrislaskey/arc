//! Review message records: the `ReviewMessage` schema, its baseline
//! validation, and the reads and writes of `app_reviews_messages`. An
//! online table: no device holds it. A message is seen as its review is.
//! Callers own and commit the transaction. Writes are crate-private:
//! each is an event applied by `app::reviews_messages`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::app_reviews_comments;
use crate::data::app_sync_changes;
use crate::database::Transaction;
use crate::deployment::Role;

pub const TABLE: &str = "app_reviews_messages";

/// What a person sent a review's agent after submitting it: a reply
/// under a comment, or, with no comment, about the whole review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewMessage {
    pub id: Uuid,
    pub review_id: Uuid,
    pub comment_id: Option<Uuid>,
    /// Who sent it.
    pub user_id: Uuid,
    /// What the person wrote.
    pub body: String,
    /// What Arc typed into the agent's terminal: the body, marked with
    /// its comment's number and line for a reply.
    pub prompt: String,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Why a message may not be written.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReviewMessageInvalid {
    #[error("a message needs some text")]
    BlankBody,
    #[error(
        "a message has {} characters at most",
        app_reviews_comments::MAX_BODY_LENGTH
    )]
    BodyTooLong,
}

/// A message that passed validation, which `create` requires.
pub struct AcceptedReviewMessage(ReviewMessage);

impl AcceptedReviewMessage {
    /// Checks the message, with its body trimmed as it is kept.
    pub fn new(message: ReviewMessage) -> Result<AcceptedReviewMessage, ReviewMessageInvalid> {
        let body = checked_body(&message.body)?;
        Ok(AcceptedReviewMessage(ReviewMessage { body, ..message }))
    }

    /// The accepted message, owned.
    pub fn into_row(self) -> ReviewMessage {
        self.0
    }
}

/// The body as it is kept: trimmed, not blank and not too long.
pub fn checked_body(body: &str) -> Result<String, ReviewMessageInvalid> {
    let body = body.trim();
    if body.is_empty() {
        return Err(ReviewMessageInvalid::BlankBody);
    }
    if body.chars().count() > app_reviews_comments::MAX_BODY_LENGTH {
        return Err(ReviewMessageInvalid::BodyTooLong);
    }
    Ok(body.to_string())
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

/// The review's live messages, oldest first.
pub async fn list_in_review(
    tx: &mut Transaction,
    review_id: Uuid,
) -> Result<Vec<ReviewMessage>, sqlx::Error> {
    query!(tx, list_in_review(review_id))
}

/// The row by its id, deleted or not.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<ReviewMessage>, sqlx::Error> {
    query!(tx, get(id))
}

/// Inserts a new row, and records its change in `app_sync_changes` on
/// the server, for the updates, see `docs/design/updates.md`.
pub(crate) async fn create(
    tx: &mut Transaction,
    role: Role,
    message: AcceptedReviewMessage,
) -> Result<ReviewMessage, sqlx::Error> {
    let message = message.into_row();
    app_sync_changes::record(tx, role, TABLE, message.id).await?;
    query!(tx, insert(&message))?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reviews_messages_accepted_trims_and_refuses_a_blank_body() {
        let now = Utc::now();
        let message = ReviewMessage {
            id: Uuid::now_v7(),
            review_id: Uuid::now_v7(),
            comment_id: None,
            user_id: Uuid::now_v7(),
            body: " Thanks ".to_string(),
            prompt: "Thanks".to_string(),
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        };
        let accepted = AcceptedReviewMessage::new(message.clone())
            .expect("accepted")
            .into_row();
        assert_eq!(accepted.body, "Thanks");
        let blank = ReviewMessage {
            body: " ".to_string(),
            ..message
        };
        assert_eq!(
            AcceptedReviewMessage::new(blank).err(),
            Some(ReviewMessageInvalid::BlankBody)
        );
    }
}
