//! The `app_projects` table. Ids are UUIDv7 text, as in every SQLite
//! table; the row type here turns them into `Project`'s `Uuid`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::{Project, ProjectStatus};

#[derive(FromRow)]
struct ProjectRow {
    id: Hyphenated,
    community_id: Hyphenated,
    user_id: Hyphenated,
    name: String,
    repository_path: String,
    branch: String,
    base_branch: String,
    worktree_path: String,
    artifacts_directory: String,
    status: String,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<ProjectRow> for Project {
    type Error = sqlx::Error;

    fn try_from(row: ProjectRow) -> Result<Project, sqlx::Error> {
        let status = ProjectStatus::from_stored(&row.status).ok_or_else(|| {
            sqlx::Error::Decode(format!("unknown project status {}", row.status).into())
        })?;
        Ok(Project {
            id: row.id.into_uuid(),
            community_id: row.community_id.into_uuid(),
            user_id: row.user_id.into_uuid(),
            name: row.name,
            repository_path: row.repository_path,
            branch: row.branch,
            base_branch: row.base_branch,
            worktree_path: row.worktree_path,
            artifacts_directory: row.artifacts_directory,
            status,
            inserted_at: row.inserted_at,
            updated_at: row.updated_at,
            version: row.version,
            deleted_at: row.deleted_at,
        })
    }
}

macro_rules! select {
    ($($rest:expr),+ $(,)?) => {
        concat!(
            "SELECT id, community_id, user_id, name, repository_path, branch, base_branch, worktree_path, artifacts_directory, status, inserted_at, updated_at, version, deleted_at FROM app_projects ",
            $($rest),+
        )
    };
}

/// The projects the user, `$1`, sees: in a community they are a live
/// member of.
macro_rules! visible_to {
    () => {
        "community_id IN (SELECT community_id FROM app_users_communities WHERE user_id = $1 AND deleted_at IS NULL)"
    };
}

pub async fn list_visible_in_community(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    community_id: Uuid,
) -> Result<Vec<Project>, sqlx::Error> {
    let rows: Vec<ProjectRow> = sqlx::query_as(select!(
        "WHERE community_id = $2 AND deleted_at IS NULL AND ",
        visible_to!(),
        " ORDER BY inserted_at DESC, id DESC"
    ))
    .bind(user_id.hyphenated())
    .bind(community_id.hyphenated())
    .fetch_all(connection)
    .await?;
    rows.into_iter().map(Project::try_from).collect()
}

pub async fn get_visible(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Project>, sqlx::Error> {
    let row: Option<ProjectRow> = sqlx::query_as(select!(
        "WHERE id = $2 AND deleted_at IS NULL AND ",
        visible_to!()
    ))
    .bind(user_id.hyphenated())
    .bind(id.hyphenated())
    .fetch_optional(connection)
    .await?;
    row.map(Project::try_from).transpose()
}

pub async fn get(
    connection: &mut SqliteConnection,
    id: Uuid,
) -> Result<Option<Project>, sqlx::Error> {
    let row: Option<ProjectRow> = sqlx::query_as(select!("WHERE id = $1"))
        .bind(id.hyphenated())
        .fetch_optional(connection)
        .await?;
    row.map(Project::try_from).transpose()
}

pub async fn insert(
    connection: &mut SqliteConnection,
    project: &Project,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_projects (id, community_id, user_id, name, repository_path, branch, base_branch, worktree_path, artifacts_directory, status, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(project.id.hyphenated())
    .bind(project.community_id.hyphenated())
    .bind(project.user_id.hyphenated())
    .bind(&project.name)
    .bind(&project.repository_path)
    .bind(&project.branch)
    .bind(&project.base_branch)
    .bind(&project.worktree_path)
    .bind(&project.artifacts_directory)
    .bind(project.status.as_str())
    .bind(project.inserted_at)
    .bind(project.updated_at)
    .bind(project.version)
    .bind(project.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update_status(
    connection: &mut SqliteConnection,
    id: Uuid,
    status: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_projects SET status = $2, updated_at = $3, version = version + 1 WHERE id = $1",
    )
    .bind(id.hyphenated())
    .bind(status)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
