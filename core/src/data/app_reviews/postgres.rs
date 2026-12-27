//! The `app_reviews` table, the counterpart of `sqlite` with native uuid
//! and timestamptz columns.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::Review;

#[derive(FromRow)]
struct ReviewRow {
    id: Uuid,
    project_id: Uuid,
    user_id: Uuid,
    number: i32,
    note: String,
    plan: Option<String>,
    agent_id: Option<Uuid>,
    submitted_at: Option<DateTime<Utc>>,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<ReviewRow> for Review {
    fn from(row: ReviewRow) -> Review {
        Review {
            id: row.id,
            project_id: row.project_id,
            user_id: row.user_id,
            number: row.number,
            note: row.note,
            plan: row.plan,
            agent_id: row.agent_id,
            submitted_at: row.submitted_at,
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
            "SELECT id, project_id, user_id, number, note, plan, agent_id, submitted_at, inserted_at, updated_at, version, deleted_at FROM app_reviews ",
            $($rest),+
        )
    };
}

/// The reviews the user, `$1`, sees: in a live project of a community
/// they are a live member of, submitted or their own.
macro_rules! visible_to {
    () => {
        "(submitted_at IS NOT NULL OR user_id = $1) AND project_id IN (SELECT id FROM app_projects WHERE deleted_at IS NULL AND community_id IN (SELECT community_id FROM app_users_communities WHERE user_id = $1 AND deleted_at IS NULL))"
    };
}

pub async fn list_visible_in_project(
    connection: &mut PgConnection,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<Review>, sqlx::Error> {
    let rows: Vec<ReviewRow> = sqlx::query_as(select!(
        "WHERE project_id = $2 AND plan IS NULL AND deleted_at IS NULL AND ",
        visible_to!(),
        " ORDER BY number DESC"
    ))
    .bind(user_id)
    .bind(project_id)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(Review::from).collect())
}

pub async fn list_visible_in_plan(
    connection: &mut PgConnection,
    user_id: Uuid,
    project_id: Uuid,
    plan: &str,
) -> Result<Vec<Review>, sqlx::Error> {
    let rows: Vec<ReviewRow> = sqlx::query_as(select!(
        "WHERE project_id = $2 AND plan = $3 AND deleted_at IS NULL AND ",
        visible_to!(),
        " ORDER BY number DESC"
    ))
    .bind(user_id)
    .bind(project_id)
    .bind(plan)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(Review::from).collect())
}

pub async fn get_visible(
    connection: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Review>, sqlx::Error> {
    let row: Option<ReviewRow> = sqlx::query_as(select!(
        "WHERE id = $2 AND deleted_at IS NULL AND ",
        visible_to!()
    ))
    .bind(user_id)
    .bind(id)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Review::from))
}

pub async fn get(connection: &mut PgConnection, id: Uuid) -> Result<Option<Review>, sqlx::Error> {
    let row: Option<ReviewRow> = sqlx::query_as(select!("WHERE id = $1"))
        .bind(id)
        .fetch_optional(connection)
        .await?;
    Ok(row.map(Review::from))
}

pub async fn get_draft(
    connection: &mut PgConnection,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Option<Review>, sqlx::Error> {
    let row: Option<ReviewRow> = sqlx::query_as(select!(
        "WHERE user_id = $1 AND project_id = $2 AND plan IS NULL AND submitted_at IS NULL AND deleted_at IS NULL ORDER BY number DESC LIMIT 1"
    ))
    .bind(user_id)
    .bind(project_id)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Review::from))
}

pub async fn get_plan_draft(
    connection: &mut PgConnection,
    user_id: Uuid,
    project_id: Uuid,
    plan: &str,
) -> Result<Option<Review>, sqlx::Error> {
    let row: Option<ReviewRow> = sqlx::query_as(select!(
        "WHERE user_id = $1 AND project_id = $2 AND plan = $3 AND submitted_at IS NULL AND deleted_at IS NULL ORDER BY number DESC LIMIT 1"
    ))
    .bind(user_id)
    .bind(project_id)
    .bind(plan)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Review::from))
}

pub async fn next_number(
    connection: &mut PgConnection,
    project_id: Uuid,
) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT COALESCE(MAX(number), 0) + 1 FROM app_reviews WHERE project_id = $1")
        .bind(project_id)
        .fetch_one(connection)
        .await
}

pub async fn insert(connection: &mut PgConnection, review: &Review) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_reviews (id, project_id, user_id, number, note, plan, agent_id, submitted_at, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(review.id)
    .bind(review.project_id)
    .bind(review.user_id)
    .bind(review.number)
    .bind(&review.note)
    .bind(&review.plan)
    .bind(review.agent_id)
    .bind(review.submitted_at)
    .bind(review.inserted_at)
    .bind(review.updated_at)
    .bind(review.version)
    .bind(review.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update_submitted(
    connection: &mut PgConnection,
    id: Uuid,
    note: &str,
    agent_id: Uuid,
    submitted_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_reviews SET note = $2, agent_id = $3, submitted_at = $4, updated_at = $5, version = version + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(note)
    .bind(agent_id)
    .bind(submitted_at)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
