//! The `app_reviews_messages` table, the counterpart of `sqlite` with
//! native uuid and timestamptz columns.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::ReviewMessage;

#[derive(FromRow)]
struct ReviewMessageRow {
    id: Uuid,
    review_id: Uuid,
    comment_id: Option<Uuid>,
    user_id: Uuid,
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
            id: row.id,
            review_id: row.review_id,
            comment_id: row.comment_id,
            user_id: row.user_id,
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
    connection: &mut PgConnection,
    review_id: Uuid,
) -> Result<Vec<ReviewMessage>, sqlx::Error> {
    let rows: Vec<ReviewMessageRow> = sqlx::query_as(
        "SELECT id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at FROM app_reviews_messages WHERE review_id = $1 AND deleted_at IS NULL ORDER BY inserted_at, id",
    )
    .bind(review_id)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(ReviewMessage::from).collect())
}

pub async fn get(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<ReviewMessage>, sqlx::Error> {
    let row: Option<ReviewMessageRow> =
        sqlx::query_as("SELECT id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at FROM app_reviews_messages WHERE id = $1")
            .bind(id)
            .fetch_optional(connection)
            .await?;
    Ok(row.map(ReviewMessage::from))
}

pub async fn insert(
    connection: &mut PgConnection,
    message: &ReviewMessage,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_reviews_messages (id, review_id, comment_id, user_id, body, prompt, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(message.id)
    .bind(message.review_id)
    .bind(message.comment_id)
    .bind(message.user_id)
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
