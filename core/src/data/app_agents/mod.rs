//! Agent records: the `Agent` schema, its baseline validation, and the
//! reads and writes of `app_agents`. An online table: no device holds
//! it. An agent is in a project, and the live members of the project's
//! community see it. Callers own and commit the transaction. Writes are
//! crate-private: each is an event applied by `app::agents`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::app_sync_changes;
use crate::database::Transaction;
use crate::deployment::Role;

pub const TABLE: &str = "app_agents";
/// The longest name, in characters.
pub const MAX_NAME_LENGTH: usize = 200;

/// The coding agent an agent runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentProgram {
    /// Claude Code, `claude`.
    #[default]
    Claude,
    /// OpenAI's Codex CLI, `codex`.
    Codex,
}

impl AgentProgram {
    /// The program as the table keeps it, and as its command is named.
    pub fn as_str(self) -> &'static str {
        match self {
            AgentProgram::Claude => "claude",
            AgentProgram::Codex => "codex",
        }
    }

    /// The program the table keeps, if it is one.
    pub fn from_stored(stored: &str) -> Option<AgentProgram> {
        match stored {
            "claude" => Some(AgentProgram::Claude),
            "codex" => Some(AgentProgram::Codex),
            _ => None,
        }
    }
}

/// The terminal an agent runs in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentTerminal {
    /// A session on the person's tmux server.
    #[default]
    Tmux,
    /// A session in the Rex app, its terminal found by block id.
    Rex,
}

impl AgentTerminal {
    /// The terminal as the table keeps it.
    pub fn as_str(self) -> &'static str {
        match self {
            AgentTerminal::Tmux => "tmux",
            AgentTerminal::Rex => "rex",
        }
    }

    /// The terminal the table keeps, if it is one.
    pub fn from_stored(stored: &str) -> Option<AgentTerminal> {
        match stored {
            "tmux" => Some(AgentTerminal::Tmux),
            "rex" => Some(AgentTerminal::Rex),
            _ => None,
        }
    }
}

/// A coding agent running in a terminal in a project's worktree, on the
/// server's machine. It keeps the ids that find its terminal and its own
/// session again; its status and messages are looked up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub id: Uuid,
    pub project_id: Uuid,
    /// Who started it.
    pub user_id: Uuid,
    pub name: String,
    pub agent: AgentProgram,
    pub terminal: AgentTerminal,
    /// tmux's session name, or Rex's session id.
    pub terminal_session_id: String,
    /// Rex's block id; none for tmux.
    pub terminal_block_id: Option<String>,
    /// The agent's own session id, which finds its transcript: chosen
    /// by Arc for Claude Code, none yet for Codex.
    pub agent_session_id: Option<String>,
    /// The `PORT` its terminal has, for the servers started there.
    pub port: i32,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
    /// When it was deleted; every read but `get` skips a deleted agent.
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Why an agent may not be written.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AgentInvalid {
    #[error("an agent needs a name")]
    BlankName,
    #[error("an agent's name has {MAX_NAME_LENGTH} characters at most")]
    NameTooLong,
    #[error("an agent needs a terminal session")]
    BlankTerminalSessionId,
    #[error("an agent's port is from 1024 to 65535")]
    PortOutOfRange,
}

/// An agent that passed validation, which `create` requires.
pub struct AcceptedAgent(Agent);

impl AcceptedAgent {
    /// Checks the agent, with its name trimmed as it is kept.
    pub fn new(agent: Agent) -> Result<AcceptedAgent, AgentInvalid> {
        let name = checked_name(&agent.name)?;
        if agent.terminal_session_id.trim().is_empty() {
            return Err(AgentInvalid::BlankTerminalSessionId);
        }
        if !(1024..=65535).contains(&agent.port) {
            return Err(AgentInvalid::PortOutOfRange);
        }
        Ok(AcceptedAgent(Agent { name, ..agent }))
    }

    /// The accepted agent.
    pub fn row(&self) -> &Agent {
        &self.0
    }

    /// The accepted agent, owned.
    pub fn into_row(self) -> Agent {
        self.0
    }
}

/// The name as it is kept: trimmed, not blank and not too long.
pub fn checked_name(name: &str) -> Result<String, AgentInvalid> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AgentInvalid::BlankName);
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AgentInvalid::NameTooLong);
    }
    Ok(name.to_string())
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

/// The project's live agents, newest first, with an ID tie-breaker:
/// none unless the user is a live member of its community.
pub async fn list_visible_in_project(
    tx: &mut Transaction,
    user_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<Agent>, sqlx::Error> {
    query!(tx, list_visible_in_project(user_id, project_id))
}

/// The live agent, if the user is a live member of its project's
/// community.
pub async fn get_visible(
    tx: &mut Transaction,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Agent>, sqlx::Error> {
    query!(tx, get_visible(user_id, id))
}

/// The row by its id, whoever sees it, deleted or not.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<Agent>, sqlx::Error> {
    query!(tx, get(id))
}

/// How many agents running the program the project has had, deleted
/// ones too, so a default name is never used twice.
pub async fn count_in_project(
    tx: &mut Transaction,
    project_id: Uuid,
    agent: AgentProgram,
) -> Result<i64, sqlx::Error> {
    query!(tx, count_in_project(project_id, agent.as_str()))
}

/// The ports the live agents hold, in every project: they share the
/// server's machine.
pub async fn list_live_ports(tx: &mut Transaction) -> Result<Vec<i32>, sqlx::Error> {
    query!(tx, list_live_ports())
}

/// Inserts a new row, and records its change in `app_sync_changes` on
/// the server, for the updates, see `docs/design/updates.md`.
pub(crate) async fn create(
    tx: &mut Transaction,
    role: Role,
    agent: AcceptedAgent,
) -> Result<Agent, sqlx::Error> {
    let agent = agent.into_row();
    app_sync_changes::record(tx, role, TABLE, agent.id).await?;
    query!(tx, insert(&agent))?;
    Ok(agent)
}

/// Sets the agent's `deleted_at`, a soft delete, and records its change
/// in `app_sync_changes` on the server. Answers the row as it now is.
pub(crate) async fn delete(
    tx: &mut Transaction,
    role: Role,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<Agent, sqlx::Error> {
    app_sync_changes::record(tx, role, TABLE, id).await?;
    query!(tx, delete(id, now))?;
    get(tx, id).await?.ok_or(sqlx::Error::RowNotFound)
}

/// Keeps the ids of the agent's new terminal, as Continue started it,
/// and records its change in `app_sync_changes` on the server. Answers
/// the row as it now is.
pub(crate) async fn update_terminal(
    tx: &mut Transaction,
    role: Role,
    id: Uuid,
    terminal_session_id: &str,
    terminal_block_id: Option<&str>,
) -> Result<Agent, sqlx::Error> {
    app_sync_changes::record(tx, role, TABLE, id).await?;
    query!(
        tx,
        update_terminal(id, terminal_session_id, terminal_block_id, Utc::now())
    )?;
    get(tx, id).await?.ok_or(sqlx::Error::RowNotFound)
}

/// Keeps the agent's current session id, as its own files report it:
/// Codex's once found, Claude Code's after a `/clear`. A change the
/// server finds, not one a person makes, so no event; the row's version
/// goes up and its change is recorded, for the updates.
pub(crate) async fn update_agent_session_id(
    tx: &mut Transaction,
    role: Role,
    id: Uuid,
    agent_session_id: &str,
) -> Result<(), sqlx::Error> {
    app_sync_changes::record(tx, role, TABLE, id).await?;
    query!(
        tx,
        update_agent_session_id(id, agent_session_id, Utc::now())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent() -> Agent {
        let now = Utc::now();
        Agent {
            id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            name: " claude 1 ".to_string(),
            agent: AgentProgram::Claude,
            terminal: AgentTerminal::Tmux,
            terminal_session_id: "sign-in-providers-claude-1".to_string(),
            terminal_block_id: None,
            agent_session_id: Some(Uuid::now_v7().to_string()),
            port: 4001,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    #[test]
    fn agents_accepted_trims_the_name() {
        let accepted = AcceptedAgent::new(agent()).expect("accepted").into_row();
        assert_eq!(accepted.name, "claude 1");
    }

    #[test]
    fn agents_accepted_refuses_a_blank_name_session_and_a_low_port() {
        let blank = Agent {
            name: "  ".to_string(),
            ..agent()
        };
        assert_eq!(
            AcceptedAgent::new(blank).err(),
            Some(AgentInvalid::BlankName)
        );
        let no_session = Agent {
            terminal_session_id: String::new(),
            ..agent()
        };
        assert_eq!(
            AcceptedAgent::new(no_session).err(),
            Some(AgentInvalid::BlankTerminalSessionId)
        );
        let low_port = Agent {
            port: 80,
            ..agent()
        };
        assert_eq!(
            AcceptedAgent::new(low_port).err(),
            Some(AgentInvalid::PortOutOfRange)
        );
    }

    #[test]
    fn agents_program_and_terminal_round_trip() {
        for program in [AgentProgram::Claude, AgentProgram::Codex] {
            assert_eq!(AgentProgram::from_stored(program.as_str()), Some(program));
        }
        for terminal in [AgentTerminal::Tmux, AgentTerminal::Rex] {
            assert_eq!(
                AgentTerminal::from_stored(terminal.as_str()),
                Some(terminal)
            );
        }
        assert_eq!(AgentProgram::from_stored("cursor"), None);
    }
}
