//! The `accounts_users_identities` table on PostgreSQL, the counterpart
//! of `sqlite`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::Identity;

macro_rules! columns {
    () => {
        "id, user_id, provider, subject, email, refresh_token, inserted_at, updated_at, \
         last_signed_in_at"
    };
}

#[derive(FromRow)]
struct IdentityRow {
    id: Uuid,
    user_id: Uuid,
    provider: String,
    subject: String,
    email: String,
    refresh_token: Option<String>,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    last_signed_in_at: DateTime<Utc>,
}

impl From<IdentityRow> for Identity {
    fn from(row: IdentityRow) -> Identity {
        Identity {
            id: row.id,
            user_id: row.user_id,
            provider: row.provider,
            subject: row.subject,
            email: row.email,
            refresh_token: row.refresh_token,
            inserted_at: row.inserted_at,
            updated_at: row.updated_at,
            last_signed_in_at: row.last_signed_in_at,
        }
    }
}

pub async fn insert(connection: &mut PgConnection, identity: &Identity) -> Result<(), sqlx::Error> {
    sqlx::query(concat!(
        "INSERT INTO accounts_users_identities (",
        columns!(),
        ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
    ))
    .bind(identity.id)
    .bind(identity.user_id)
    .bind(&identity.provider)
    .bind(&identity.subject)
    .bind(&identity.email)
    .bind(&identity.refresh_token)
    .bind(identity.inserted_at)
    .bind(identity.updated_at)
    .bind(identity.last_signed_in_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn get(connection: &mut PgConnection, id: Uuid) -> Result<Option<Identity>, sqlx::Error> {
    let row: Option<IdentityRow> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM accounts_users_identities WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Identity::from))
}

pub async fn get_by_subject(
    connection: &mut PgConnection,
    provider: &str,
    subject: &str,
) -> Result<Option<Identity>, sqlx::Error> {
    let row: Option<IdentityRow> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM accounts_users_identities WHERE provider = $1 AND subject = $2"
    ))
    .bind(provider)
    .bind(subject)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Identity::from))
}

pub async fn list_of_user(
    connection: &mut PgConnection,
    user_id: Uuid,
) -> Result<Vec<Identity>, sqlx::Error> {
    let rows: Vec<IdentityRow> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM accounts_users_identities WHERE user_id = $1 ORDER BY inserted_at, id"
    ))
    .bind(user_id)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(Identity::from).collect())
}

pub async fn update_signed_in(
    connection: &mut PgConnection,
    id: Uuid,
    refresh_token: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE accounts_users_identities
         SET last_signed_in_at = $2, updated_at = $2,
           refresh_token = COALESCE($3, refresh_token)
         WHERE id = $1",
    )
    .bind(id)
    .bind(now)
    .bind(refresh_token)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn delete(connection: &mut PgConnection, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM accounts_users_identities WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn delete_of_user(
    connection: &mut PgConnection,
    user_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM accounts_users_identities WHERE user_id = $1")
        .bind(user_id)
        .execute(connection)
        .await?;
    Ok(())
}
