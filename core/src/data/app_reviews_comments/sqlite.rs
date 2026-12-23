//! The `app_reviews_comments` table. Ids are UUIDv7 text, as in every
//! SQLite table; the row type here turns them into `ReviewComment`'s
//! `Uuid`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::ReviewComment;

#[derive(FromRow)]
struct ReviewCommentRow {
    id: Hyphenated,
    review_id: Hyphenated,
    project_id: Hyphenated,
    user_id: Hyphenated,
    path: String,
    line: i32,
    end_line: i32,
    line_text: String,
    commit_sha: String,
    body: String,
    resolved_at: Option<DateTime<Utc>>,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<ReviewCommentRow> for ReviewComment {
    fn from(row: ReviewCommentRow) -> ReviewComment {
        ReviewComment {
            id: row.id.into_uuid(),
            review_id: row.review_id.into_uuid(),
            project_id: row.project_id.into_uuid(),
            user_id: row.user_id.into_uuid(),
            path: row.path,
            line: row.line,
            end_line: row.end_line,
            line_text: row.line_text,
            commit_sha: row.commit_sha,
            body: row.body,
            resolved_at: row.resolved_at,
            inserted_at: row.inserted_at,
            updated_at: row.updated_at,
            version: row.version,
            deleted_at: row.deleted_at,
        }
    }
}

macro_rules! select {
    ($($rest:expr),+ $(,)?) => {
        concat!(
            "SELECT id, review_id, project_id, user_id, path, line, end_line, line_text, commit_sha, body, resolved_at, inserted_at, updated_at, version, deleted_at FROM app_reviews_comments ",
            $($rest),+
        )
    };
}

/// The comments the user, `$1`, sees: of a review they see, see
/// `app_reviews`.
macro_rules! visible_to {
    () => {
        "review_id IN (SELECT id FROM app_reviews WHERE deleted_at IS NULL AND (submitted_at IS NOT NULL OR user_id = $1) AND project_id IN (SELECT id FROM app_projects WHERE deleted_at IS NULL AND community_id IN (SELECT community_id FROM app_users_communities WHERE user_id = $1 AND deleted_at IS NULL)))"
    };
}

pub async fn list_visible_in_project(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<ReviewComment>, sqlx::Error> {
    let rows: Vec<ReviewCommentRow> = sqlx::query_as(select!(
        "WHERE project_id = $2 AND deleted_at IS NULL AND ",
        visible_to!(),
        " ORDER BY path, line, inserted_at"
    ))
    .bind(user_id.hyphenated())
    .bind(project_id.hyphenated())
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(ReviewComment::from).collect())
}

pub async fn list_in_review(
    connection: &mut SqliteConnection,
    review_id: Uuid,
) -> Result<Vec<ReviewComment>, sqlx::Error> {
    let rows: Vec<ReviewCommentRow> = sqlx::query_as(select!(
        "WHERE review_id = $1 AND deleted_at IS NULL ORDER BY path, line, inserted_at"
    ))
    .bind(review_id.hyphenated())
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(ReviewComment::from).collect())
}

pub async fn get_visible(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<ReviewComment>, sqlx::Error> {
    let row: Option<ReviewCommentRow> = sqlx::query_as(select!(
        "WHERE id = $2 AND deleted_at IS NULL AND ",
        visible_to!()
    ))
    .bind(user_id.hyphenated())
    .bind(id.hyphenated())
    .fetch_optional(connection)
    .await?;
    Ok(row.map(ReviewComment::from))
}

pub async fn get(
    connection: &mut SqliteConnection,
    id: Uuid,
) -> Result<Option<ReviewComment>, sqlx::Error> {
    let row: Option<ReviewCommentRow> = sqlx::query_as(select!("WHERE id = $1"))
        .bind(id.hyphenated())
        .fetch_optional(connection)
        .await?;
    Ok(row.map(ReviewComment::from))
}

pub async fn insert(
    connection: &mut SqliteConnection,
    comment: &ReviewComment,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_reviews_comments (id, review_id, project_id, user_id, path, line, end_line, line_text, commit_sha, body, resolved_at, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(comment.id.hyphenated())
    .bind(comment.review_id.hyphenated())
    .bind(comment.project_id.hyphenated())
    .bind(comment.user_id.hyphenated())
    .bind(&comment.path)
    .bind(comment.line)
    .bind(comment.end_line)
    .bind(&comment.line_text)
    .bind(&comment.commit_sha)
    .bind(&comment.body)
    .bind(comment.resolved_at)
    .bind(comment.inserted_at)
    .bind(comment.updated_at)
    .bind(comment.version)
    .bind(comment.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update(
    connection: &mut SqliteConnection,
    comment: &ReviewComment,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_reviews_comments SET body = $2, resolved_at = $3, updated_at = $4, version = $5, deleted_at = $6 WHERE id = $1",
    )
    .bind(comment.id.hyphenated())
    .bind(&comment.body)
    .bind(comment.resolved_at)
    .bind(comment.updated_at)
    .bind(comment.version)
    .bind(comment.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update_place(
    connection: &mut SqliteConnection,
    comment: &ReviewComment,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_reviews_comments SET line = $2, end_line = $3, line_text = $4, commit_sha = $5, updated_at = $6, version = $7 WHERE id = $1",
    )
    .bind(comment.id.hyphenated())
    .bind(comment.line)
    .bind(comment.end_line)
    .bind(&comment.line_text)
    .bind(&comment.commit_sha)
    .bind(comment.updated_at)
    .bind(comment.version)
    .execute(connection)
    .await?;
    Ok(())
}
