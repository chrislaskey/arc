//! The `app_reviews_messages` table. Ids are UUIDv7 text, as in every
//! SQLite table; the row type here turns them into `ReviewMessage`'s
//! `Uuid`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::ReviewMessage;

#[derive(FromRow)]
struct ReviewMessageRow {
    id: Hyphenated,
    review_id: Hyphenated,
    comment_id: Option<Hyphenated>,
    user_id: Hyphenated,
    body: String,
    prompt: String,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<ReviewMessageRow> for ReviewMessage {
    fn from(row: ReviewMessageRow) -> ReviewMessage {
        ReviewMessage {
            id: row.id.into_uuid(),
            review_id: row.review_id.into_uuid(),
            comment_id: row.comment_id.map(Hyphenated::into_uuid),
            user_id: row.user_id.into_uuid(),
            body: row.body,
            prompt: row.prompt,
            inserted_at: row.inserted_at,
            updated_at: row.updated_at,
            version: row.version,
            deleted_at: row.deleted_at,
        }
    }
}

pub async fn list_in_review(
    connection: &mut SqliteConnection,
    review_id: Uuid,
) -> Result<Vec<ReviewMessage>, sqlx::Error> {
    let rows: Vec<ReviewMessageRow> = sqlx::query_as(
        "SELECT id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at FROM app_reviews_messages WHERE review_id = $1 AND deleted_at IS NULL ORDER BY inserted_at, id",
    )
    .bind(review_id.hyphenated())
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(ReviewMessage::from).collect())
}

pub async fn get(
    connection: &mut SqliteConnection,
    id: Uuid,
) -> Result<Option<ReviewMessage>, sqlx::Error> {
    let row: Option<ReviewMessageRow> =
        sqlx::query_as("SELECT id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at FROM app_reviews_messages WHERE id = $1")
            .bind(id.hyphenated())
            .fetch_optional(connection)
            .await?;
    Ok(row.map(ReviewMessage::from))
}

pub async fn insert(
    connection: &mut SqliteConnection,
    message: &ReviewMessage,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_reviews_messages (id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(message.id.hyphenated())
    .bind(message.review_id.hyphenated())
    .bind(message.comment_id.map(|id| id.hyphenated()))
    .bind(message.user_id.hyphenated())
    .bind(&message.body)
    .bind(&message.prompt)
    .bind(message.inserted_at)
    .bind(message.updated_at)
    .bind(message.version)
    .bind(message.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}
