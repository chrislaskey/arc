//! The `app_agents` table. Ids are UUIDv7 text, as in every SQLite
//! table; the row type here turns them into `Agent`'s `Uuid`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::{Agent, AgentProgram, AgentTerminal};

#[derive(FromRow)]
struct AgentRow {
    id: Hyphenated,
    project_id: Hyphenated,
    user_id: Hyphenated,
    name: String,
    agent: String,
    terminal: String,
    terminal_session_id: String,
    terminal_block_id: Option<String>,
    agent_session_id: Option<String>,
    port: i32,
    inserted_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<AgentRow> for Agent {
    type Error = sqlx::Error;

    fn try_from(row: AgentRow) -> Result<Agent, sqlx::Error> {
        let agent = AgentProgram::from_stored(&row.agent)
            .ok_or_else(|| sqlx::Error::Decode(format!("unknown agent {}", row.agent).into()))?;
        let terminal = AgentTerminal::from_stored(&row.terminal).ok_or_else(|| {
            sqlx::Error::Decode(format!("unknown terminal {}", row.terminal).into())
        })?;
        Ok(Agent {
            id: row.id.into_uuid(),
            project_id: row.project_id.into_uuid(),
            user_id: row.user_id.into_uuid(),
            name: row.name,
            agent,
            terminal,
            terminal_session_id: row.terminal_session_id,
            terminal_block_id: row.terminal_block_id,
            agent_session_id: row.agent_session_id,
            port: row.port,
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
            "SELECT id, project_id, user_id, name, agent, terminal, terminal_session_id, terminal_block_id, agent_session_id, port, inserted_at, updated_at, version, deleted_at FROM app_agents ",
            $($rest),+
        )
    };
}

/// The agents the user, `$1`, sees: in a live project of a community
/// they are a live member of.
macro_rules! visible_to {
    () => {
        "project_id IN (SELECT id FROM app_projects WHERE deleted_at IS NULL AND community_id IN (SELECT community_id FROM app_users_communities WHERE user_id = $1 AND deleted_at IS NULL))"
    };
}

pub async fn list_visible_in_project(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<Agent>, sqlx::Error> {
    let rows: Vec<AgentRow> = sqlx::query_as(select!(
        "WHERE project_id = $2 AND deleted_at IS NULL AND ",
        visible_to!(),
        " ORDER BY inserted_at DESC, id DESC"
    ))
    .bind(user_id.hyphenated())
    .bind(project_id.hyphenated())
    .fetch_all(connection)
    .await?;
    rows.into_iter().map(Agent::try_from).collect()
}

pub async fn get_visible(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Agent>, sqlx::Error> {
    let row: Option<AgentRow> = sqlx::query_as(select!(
        "WHERE id = $2 AND deleted_at IS NULL AND ",
        visible_to!()
    ))
    .bind(user_id.hyphenated())
    .bind(id.hyphenated())
    .fetch_optional(connection)
    .await?;
    row.map(Agent::try_from).transpose()
}

pub async fn get(
    connection: &mut SqliteConnection,
    id: Uuid,
) -> Result<Option<Agent>, sqlx::Error> {
    let row: Option<AgentRow> = sqlx::query_as(select!("WHERE id = $1"))
        .bind(id.hyphenated())
        .fetch_optional(connection)
        .await?;
    row.map(Agent::try_from).transpose()
}

pub async fn count_in_project(
    connection: &mut SqliteConnection,
    project_id: Uuid,
    agent: &str,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT COUNT(*) FROM app_agents WHERE project_id = $1 AND agent = $2")
        .bind(project_id.hyphenated())
        .bind(agent)
        .fetch_one(connection)
        .await
}

pub async fn list_live_ports(connection: &mut SqliteConnection) -> Result<Vec<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT port FROM app_agents WHERE deleted_at IS NULL ORDER BY port")
        .fetch_all(connection)
        .await
}

pub async fn insert(connection: &mut SqliteConnection, agent: &Agent) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_agents (id, project_id, user_id, name, agent, terminal, terminal_session_id, terminal_block_id, agent_session_id, port, inserted_at, updated_at, version, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(agent.id.hyphenated())
    .bind(agent.project_id.hyphenated())
    .bind(agent.user_id.hyphenated())
    .bind(&agent.name)
    .bind(agent.agent.as_str())
    .bind(agent.terminal.as_str())
    .bind(&agent.terminal_session_id)
    .bind(&agent.terminal_block_id)
    .bind(&agent.agent_session_id)
    .bind(agent.port)
    .bind(agent.inserted_at)
    .bind(agent.updated_at)
    .bind(agent.version)
    .bind(agent.deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update_agent_session_id(
    connection: &mut SqliteConnection,
    id: Uuid,
    agent_session_id: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_agents SET agent_session_id = $2, updated_at = $3, version = version + 1 WHERE id = $1",
    )
    .bind(id.hyphenated())
    .bind(agent_session_id)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn delete(
    connection: &mut SqliteConnection,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_agents SET deleted_at = $2, updated_at = $2, version = version + 1 WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id.hyphenated())
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn update_terminal(
    connection: &mut SqliteConnection,
    id: Uuid,
    terminal_session_id: &str,
    terminal_block_id: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE app_agents SET terminal_session_id = $2, terminal_block_id = $3, updated_at = $4, version = version + 1 WHERE id = $1",
    )
    .bind(id.hyphenated())
    .bind(terminal_session_id)
    .bind(terminal_block_id)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
