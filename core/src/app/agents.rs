//! Agents: a coding agent (`claude` or `codex`) running in a terminal in
//! a project's worktree, see `docs/suggestions/arc-agents.md`. An online
//! table, as projects are: the server holds it and runs the terminals
//! on its machine, so a device asks it for every read and write,
//! `sync::online_reads` and `sync::online_writes`. A local user has no
//! server, so has no agents.
//!
//! Creating an agent starts a terminal in the project's worktree, a tmux
//! or a Rex session, as the event is applied, and types the agent's
//! command into it: Claude Code with a session id Arc picks, so its
//! transcript is found again.
//! Each agent's terminal has a `PORT` of its own, the lowest from 4001
//! that no live agent holds. The status and messages are looked up, never
//! stored; they come later, as do Stop and Continue.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::app::plans;
use crate::app::projects;
use crate::app::users::UserError;
use crate::data::app_agents::{
    self, AcceptedAgent, Agent, AgentInvalid, AgentProgram, AgentTerminal, TABLE,
};
use crate::data::app_events::{self, Conflicts, Event, EventKind, Fields};
use crate::data::app_projects::{self, Project};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::helpers::json;
use crate::services::agents::{claude_code, codex, container::Container};
use crate::services::login_shells;
use crate::services::rex::Rex;
use crate::services::terminal_app::{self, TerminalApp};
use crate::services::tmux::{self, Tmux};
use crate::sync::event_table::{EventTable, Mode, Owner};
use crate::sync::events::{self, Answer, AnswerStatus};
use crate::sync::online_reads::{self, OnlineReadError};
use crate::sync::online_writes::{self, OnlineWriteError};
use crate::sync::synced_table::TableError;
use crate::sync::{self, TableRow};

/// The fields an event may set when it creates an agent. The server
/// sets the terminal, its ids and the port.
const CREATE_FIELDS: &[&str] = &["project_id", "name", "agent", "terminal"];
/// The field an event may change: an agent is only deleted.
const DELETE_FIELDS: &[&str] = &["deleted_at"];
/// Where a refusal from the terminal starts its reason.
const TERMINAL_REFUSAL: &str = "terminal: ";
/// The port the first agent gets, as in Code Reviewer.
const FIRST_PORT: i32 = 4001;
/// The variable an agent's port is set in.
const PORT_VARIABLE: &str = "PORT";
/// The variable the project's artifacts directory is set in.
const ARTIFACTS_DIRECTORY_VARIABLE: &str = "ARC_ARTIFACTS_DIRECTORY";
/// The variable the agent's instructions are set in, so the command
/// typed into the terminal stays short: a new shell keeps at most 1024
/// bytes typed before it reads them, and drops the rest and the Enter.
pub(crate) const AGENT_INSTRUCTIONS_VARIABLE: &str = "ARC_AGENT_INSTRUCTIONS";
/// How many numbered session names are tried when one is taken.
const SESSION_NAME_ATTEMPTS: usize = 100;

/// What New agent asks for. A blank name is `<agent> <n>`, such as
/// `claude 1`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNew {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub agent: AgentProgram,
    #[serde(default)]
    pub terminal: AgentTerminal,
}

/// The settings the server found, once per run, see
/// `AgentSettings::detected`.
static DETECTED: OnceCell<AgentSettings> = OnceCell::const_new();

/// Where the server runs agents and reads their files: its tmux, its Rex
/// when installed, the shell a tmux session runs, the command typed in
/// for each agent, and Claude Code's directory, `~/.claude`. Typed
/// into a login shell, so the commands are found on the person's own
/// PATH.
#[derive(Clone, Debug)]
pub struct AgentSettings {
    pub tmux: Tmux,
    pub rex: Option<Rex>,
    pub shell: String,
    pub claude_command: String,
    pub codex_command: String,
    /// Optional server-only override for a single checkout.
    pub codex_container: Option<Container>,
    pub claude_directory: Option<PathBuf>,
    /// Where Codex keeps its rollouts, `~/.codex/sessions`.
    pub codex_sessions_directory: Option<PathBuf>,
    /// The terminal app Show in terminal opens a tmux session in.
    pub terminal_app: TerminalApp,
}

impl AgentSettings {
    /// The server's own, found the first time they are asked for and
    /// kept while it runs, as Code Reviewer does: finding tmux asks the
    /// login shell, too slow for every status.
    pub async fn detected() -> &'static AgentSettings {
        DETECTED.get_or_init(AgentSettings::detect).await
    }

    /// The person's shell, the tmux it finds, and Rex when installed.
    async fn detect() -> AgentSettings {
        let shell = login_shells::detect().await;
        AgentSettings {
            tmux: Tmux::detect(&shell).await,
            rex: Rex::find(),
            shell,
            claude_command: AgentProgram::Claude.as_str().to_string(),
            codex_container: Container::configured(),
            codex_command: AgentProgram::Codex.as_str().to_string(),
            claude_directory: claude_code::claude_directory(),
            codex_sessions_directory: codex::sessions_directory(),
            terminal_app: terminal_app::list_terminal_apps()
                .await
                .into_iter()
                .find(|app| app.path.is_some())
                .map_or(TerminalApp::Terminal, |app| app.id),
        }
    }

    /// Select the rollout directory with the same repository match as launch.
    pub(crate) async fn for_project(
        deployment: &Deployment,
        user: &User,
        project_id: Uuid,
    ) -> Result<Self, AgentError> {
        let mut settings = Self::detected().await.clone();
        if let Some(container) = &settings.codex_container {
            let project = projects::get(deployment, user, project_id)
                .await
                .map_err(|_| AgentError::ProjectNotFound)?;
            if container.repository == Path::new(&project.repository_path) {
                settings.codex_sessions_directory = container.sessions.clone();
            } else {
                settings.codex_container = None;
            }
        }
        Ok(settings)
    }

    /// What is typed into the terminal to start the agent, told where
    /// the project's artifacts go, see `artifacts_instructions_options`.
    fn command(
        &self,
        agent: AgentProgram,
        agent_session_id: Option<&str>,
        artifacts_directory: &str,
    ) -> String {
        let instructions = artifacts_instructions_options(agent, artifacts_directory);
        match (agent, agent_session_id) {
            (AgentProgram::Claude, Some(id)) => {
                format!("{} --session-id {id}{instructions}", self.claude_command)
            }
            (AgentProgram::Claude, None) => format!("{}{instructions}", self.claude_command),
            (AgentProgram::Codex, _) => format!("{}{instructions}", self.codex_command),
        }
    }

    /// What is typed into a new terminal to resume the agent's session:
    /// `claude --resume <id>`, `codex resume <id>`, or the agent anew
    /// when its session id isn't known. A resumed session keeps no
    /// instructions, so they are given again.
    pub(crate) fn resume_command(
        &self,
        agent: AgentProgram,
        agent_session_id: Option<&str>,
        artifacts_directory: &str,
    ) -> String {
        let instructions = artifacts_instructions_options(agent, artifacts_directory);
        match (agent, agent_session_id) {
            (AgentProgram::Claude, Some(id)) => {
                format!("{} --resume {id}{instructions}", self.claude_command)
            }
            (AgentProgram::Codex, Some(id)) => {
                format!("{}{instructions} resume {id}", self.codex_command)
            }
            (program, None) => self.command(program, None, artifacts_directory),
        }
    }
}

/// What an agent is told about the project's artifacts directory, so
/// the files it makes for the person show on the Artifacts page, and how
/// a plan's files there are written (`plans::instructions`). No
/// apostrophes, so it reads the same once shell quoted.
pub(crate) fn artifacts_instructions(artifacts_directory: &str) -> String {
    format!(
        "The artifacts directory of this project is {artifacts_directory} \
         (also in ${ARTIFACTS_DIRECTORY_VARIABLE}). \
         Arc shows the person the files there, on the Artifacts page of the project. \
         Save in it what you make for the person to look at: plans, notes, \
         screenshots, recordings, and HTML pages they can open and use. \
         Create the directory when it is missing. Never commit it. {}",
        plans::instructions()
    )
}

/// The options that give the agent `artifacts_instructions`, read
/// from `AGENT_INSTRUCTIONS_VARIABLE`, with a space before them, or
/// nothing when the project has no directory: Claude Code's
/// `--append-system-prompt`, Codex's `developer_instructions`.
fn artifacts_instructions_options(agent: AgentProgram, artifacts_directory: &str) -> String {
    if artifacts_directory.trim().is_empty() {
        return String::new();
    }
    instructions_options(agent)
}

/// The options that give the agent the instructions read from
/// `AGENT_INSTRUCTIONS_VARIABLE`, with a space before them: Claude
/// Code's `--append-system-prompt`, Codex's `developer_instructions`.
pub(crate) fn instructions_options(agent: AgentProgram) -> String {
    match agent {
        AgentProgram::Claude => {
            format!(" --append-system-prompt \"${AGENT_INSTRUCTIONS_VARIABLE}\"")
        }
        AgentProgram::Codex => {
            format!(" -c \"developer_instructions=${AGENT_INSTRUCTIONS_VARIABLE}\"")
        }
    }
}

/// The value of `AGENT_INSTRUCTIONS_VARIABLE` for the agent: the
/// `artifacts_instructions` for Claude Code, and for Codex the same as
/// a TOML string. `None` when the project has no directory.
fn agent_instructions_value(agent: AgentProgram, artifacts_directory: &str) -> Option<String> {
    if artifacts_directory.trim().is_empty() {
        return None;
    }
    Some(instructions_value(
        agent,
        &artifacts_instructions(artifacts_directory),
    ))
}

/// The value of `AGENT_INSTRUCTIONS_VARIABLE` for the instructions: the
/// text for Claude Code, and for Codex the same as a TOML string.
pub(crate) fn instructions_value(agent: AgentProgram, instructions: &str) -> String {
    match agent {
        AgentProgram::Claude => instructions.to_string(),
        AgentProgram::Codex => serde_json::Value::String(instructions.to_string()).to_string(),
    }
}

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("agent {id} not found")]
    NotFound { id: Uuid },
    #[error("the project was not found")]
    ProjectNotFound,
    #[error("the project's worktree is missing")]
    WorktreeMissing,
    #[error(transparent)]
    Validation(#[from] AgentInvalid),
    #[error("{0}")]
    Terminal(String),
    #[error("the agent's messages could not be read: {0}")]
    Transcript(String),
    #[error("the prompt is empty")]
    PromptEmpty,
    #[error("the agent isn't running in its terminal")]
    NotRunning,
    #[error("the agent's terminal is gone")]
    TerminalGone,
    #[error("the agent's terminal is still running")]
    TerminalRunning,
    #[error("{0}")]
    PromptFile(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the change was refused: {0}")]
    Rejected(String),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    OnlineWrite(OnlineWriteError),
    #[error(transparent)]
    Record(#[from] crate::sync::events::RecordError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// A refusal by its reason, as the server answers it.
fn refused(reason: String) -> AgentError {
    if let Some(error) = reason.strip_prefix(TERMINAL_REFUSAL) {
        return AgentError::Terminal(error.to_string());
    }
    if let Some(error) = reason.strip_prefix("invalid: ") {
        return AgentError::Invalid(error.to_string());
    }
    match reason.as_str() {
        "project_not_found" => AgentError::ProjectNotFound,
        "worktree_missing" => AgentError::WorktreeMissing,
        _ => AgentError::Rejected(reason),
    }
}

impl From<OnlineWriteError> for AgentError {
    fn from(error: OnlineWriteError) -> AgentError {
        match error {
            OnlineWriteError::Rejected(reason) => refused(reason),
            error => AgentError::OnlineWrite(error),
        }
    }
}

impl From<serde_json::Error> for AgentError {
    fn from(error: serde_json::Error) -> AgentError {
        AgentError::Invalid(error.to_string())
    }
}

/// The project's agents, newest first: none unless the user is a live
/// member of its community.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Vec<Agent>, AgentError> {
    if asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/agents");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let agents = app_agents::list_visible_in_project(&mut tx, user.id, project_id).await?;
    tx.commit().await?;
    Ok(agents)
}

/// One agent, in a project of a community the user is a live member of.
pub async fn get(deployment: &Deployment, user: &User, id: Uuid) -> Result<Agent, AgentError> {
    if asks_the_server(deployment).await? {
        return Ok(online_reads::get(deployment, &format!("/api/agents/{id}")).await?);
    }
    let mut tx = deployment.begin().await?;
    let agent = app_agents::get_visible(&mut tx, user.id, id).await?;
    tx.commit().await?;
    agent.ok_or(AgentError::NotFound { id })
}

/// Stops the agent: ends its terminal on the server's machine and
/// deletes it, a soft delete. Its transcript stays where the agent
/// wrote it.
pub async fn delete(deployment: &Deployment, user: &User, id: Uuid) -> Result<(), AgentError> {
    delete_with(deployment, user, id, None).await
}

/// `delete`, with the terminal settings given, or detected on the
/// server when none are.
pub(crate) async fn delete_with(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    settings: Option<AgentSettings>,
) -> Result<(), AgentError> {
    let agent = get(deployment, user, id).await?;
    let made_at = now();
    let event = Event::update(
        TABLE,
        agent.id,
        agent.version,
        json::object_fields(json!({ "deleted_at": null })),
        json::object_fields(json!({ "deleted_at": made_at })),
        made_at,
    );
    written(deployment, user, event, settings).await?.checked()
}

/// The terminals agents can start in on the server's machine, the one
/// to offer first first: Rex when installed, then tmux.
pub async fn terminals_list(deployment: &Deployment) -> Result<Vec<AgentTerminal>, AgentError> {
    if asks_the_server(deployment).await? {
        return Ok(online_reads::get(deployment, "/api/agents/terminals").await?);
    }
    Ok(terminals_available(Rex::find().is_some()))
}

fn terminals_available(rex_installed: bool) -> Vec<AgentTerminal> {
    if rex_installed {
        vec![AgentTerminal::Rex, AgentTerminal::Tmux]
    } else {
        vec![AgentTerminal::Tmux]
    }
}

/// Starts an agent in the project's worktree, on the server's machine:
/// its terminal, with the agent's command typed in, then its row.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &AgentNew,
) -> Result<Agent, AgentError> {
    create_with(deployment, user, project_id, new, None).await
}

/// `create`, with the terminal settings given, or detected on the
/// server when none are.
pub(crate) async fn create_with(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &AgentNew,
    settings: Option<AgentSettings>,
) -> Result<Agent, AgentError> {
    let event = create_event(project_id, new)?;
    written(deployment, user, event, settings).await?.agent()
}

/// `create_with`, on the server, starting the agent with a file's text
/// as its first prompt, as New plan does.
pub(crate) async fn create_with_first_prompt(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &AgentNew,
    first_prompt_file: &Path,
    settings: &AgentSettings,
) -> Result<Agent, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let event = create_event(project_id, new)?;
    let mut tx = deployment.begin().await?;
    let applied = apply_in(
        &mut tx,
        deployment.role,
        user,
        &event,
        settings,
        Some(first_prompt_file),
    )
    .await?;
    tx.commit().await?;
    Written {
        answer: Some(applied.answer),
        agent: applied.agent,
    }
    .agent()
}

/// The event that creates the agent New agent asks for.
fn create_event(project_id: Uuid, new: &AgentNew) -> Result<Event, AgentError> {
    let name = new.name.trim();
    if !name.is_empty() {
        app_agents::checked_name(name)?;
    }
    Ok(Event::create(
        TABLE,
        Uuid::now_v7(),
        json::object_fields(json!({
            "project_id": project_id,
            "name": name,
            "agent": new.agent,
            "terminal": new.terminal,
        })),
        now(),
    ))
}

/// Whether this deployment asks the server for agents: a device does,
/// but a local user's, which has no server.
pub(crate) async fn asks_the_server(deployment: &Deployment) -> Result<bool, AgentError> {
    if deployment.role == Role::Server {
        return Ok(false);
    }
    if sync::status(deployment)
        .await
        .map_err(OnlineReadError::from)?
        .local
    {
        return Err(UserError::LocalUser.into());
    }
    Ok(true)
}

/// The event written: sent to the server from a device, applied here on
/// the server.
async fn written(
    deployment: &Deployment,
    user: &User,
    event: Event,
    settings: Option<AgentSettings>,
) -> Result<Written, AgentError> {
    if asks_the_server(deployment).await? {
        let row = online_writes::send(deployment, user, event).await?;
        let agent = row.map(|row| serde_json::from_value(row.row)).transpose()?;
        return Ok(Written {
            answer: None,
            agent,
        });
    }
    let settings = match settings {
        Some(settings) => settings,
        None => AgentSettings::detected().await.clone(),
    };
    let mut tx = deployment.begin().await?;
    let applied = apply_in(&mut tx, deployment.role, user, &event, &settings, None).await?;
    tx.commit().await?;
    Ok(Written {
        answer: Some(applied.answer),
        agent: applied.agent,
    })
}

/// A write's outcome: the answer when it was applied here, as a sent
/// one's refusal is already the error, and the agent as it now stands.
struct Written {
    answer: Option<Answer>,
    agent: Option<Agent>,
}

impl Written {
    /// Nothing, unless the answer refused the write.
    fn checked(&self) -> Result<(), AgentError> {
        let Some(answer) = &self.answer else {
            return Ok(());
        };
        match answer.status {
            AnswerStatus::Applied | AnswerStatus::Conflict => Ok(()),
            AnswerStatus::Rejected => Err(refused(
                answer
                    .reason
                    .clone()
                    .unwrap_or_else(|| "rejected".to_string()),
            )),
        }
    }

    /// The agent written, or why it wasn't.
    fn agent(self) -> Result<Agent, AgentError> {
        self.checked()?;
        self.agent
            .ok_or_else(|| AgentError::Invalid("no agent in the answer".to_string()))
    }
}

/// The agent as it travels on the wire.
pub fn table_row(agent: &Agent) -> Result<TableRow, AgentError> {
    Ok(TableRow {
        table: TABLE.to_string(),
        row: serde_json::to_value(agent)?,
    })
}

/// The name a blank one gets: the program and how many the project has
/// had of it, `claude 1` first.
fn default_name(agent: AgentProgram, count: i64) -> String {
    format!("{} {}", agent.as_str(), count + 1)
}

/// The lowest port from `FIRST_PORT` up that is not used.
fn lowest_free_port(used: &[i32]) -> i32 {
    (FIRST_PORT..=i32::from(u16::MAX))
        .find(|port| !used.contains(port))
        .unwrap_or(FIRST_PORT)
}

/// The tmux session name a person can read: `<project>-<agent>`, each
/// as lowercase words joined by `-`, short enough for tmux.
fn session_name_for(project: &Project, agent_name: &str) -> String {
    let slug = |name: &str| projects::branch_from_name(name);
    let project_part = Some(slug(&project.name)).filter(|part| !part.is_empty());
    let agent_part = Some(slug(agent_name)).filter(|part| !part.is_empty());
    let name = [project_part, agent_part]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("-");
    let name = if name.is_empty() {
        "agent".to_string()
    } else {
        name
    };
    shortened(&name, tmux::MAX_SESSION_NAME_LENGTH)
}

/// The name cut to `length` characters, without a trailing `-`. The
/// name is ASCII, so a character is a byte.
fn shortened(name: &str, length: usize) -> String {
    name.chars()
        .take(length)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string()
}

/// `name`, or `name-2`, `name-3`… when tmux already runs a session so
/// named.
pub(crate) async fn free_session_name(tmux: &Tmux, name: &str) -> Result<String, tmux::TmuxError> {
    if !tmux.has_session(name).await? {
        return Ok(name.to_string());
    }
    for number in 2..SESSION_NAME_ATTEMPTS + 2 {
        let suffix = format!("-{number}");
        let base = shortened(name, tmux::MAX_SESSION_NAME_LENGTH - suffix.len());
        let candidate = format!("{base}{suffix}");
        if !tmux.has_session(&candidate).await? {
            return Ok(candidate);
        }
    }
    Err(tmux::TmuxError::Failed {
        command: "new-session".to_string(),
        error: format!("every session name from {name} is taken"),
    })
}

/// The terminal an agent was started in: tmux's session name, or Rex's
/// session and block ids.
pub(crate) struct StartedTerminal {
    pub(crate) session_id: String,
    pub(crate) block_id: Option<String>,
}

/// Why an agent's terminal did not start.
#[derive(Debug, Error)]
pub(crate) enum StartError {
    #[error(transparent)]
    Tmux(#[from] tmux::TmuxError),
    #[error(transparent)]
    Rex(#[from] crate::services::rex::RexError),
    #[error("Rex isn't installed on the server")]
    RexMissing,
    #[error("{0}")]
    Container(String),
}

/// Starts the agent's terminal in the worktree with the agent's `PORT`,
/// and types the agent's command in: a tmux session named for the
/// project and agent, its window titled, or a Rex session labelled so,
/// its window labelled with the port. A terminal left half started is
/// ended.
pub(crate) async fn start_terminal(
    settings: &AgentSettings,
    agent: &Agent,
    project: &Project,
    command: &str,
    first_prompt: Option<&str>,
) -> Result<StartedTerminal, StartError> {
    let port = agent.port.to_string();
    let mut environment = vec![(PORT_VARIABLE, port.as_str())];
    let label = session_name_for(project, &agent.name);
    let worktree = &project.worktree_path;
    if agent.agent == AgentProgram::Codex
        && let Some(container) = &settings.codex_container
        && container.repository == Path::new(&project.repository_path)
    {
        if agent.terminal != AgentTerminal::Rex {
            return Err(StartError::Container(
                "Choose Rex for this container's Codex agents".into(),
            ));
        }
        let rex = settings.rex.as_ref().ok_or(StartError::RexMissing)?;
        let artifacts_directory = if project.artifacts_directory.trim().is_empty() {
            String::new()
        } else {
            container
                .path(Path::new(project.artifacts_directory.trim()))
                .map_err(StartError::Container)?
                .display()
                .to_string()
        };
        if !artifacts_directory.is_empty() {
            environment.push((ARTIFACTS_DIRECTORY_VARIABLE, &artifacts_directory));
        }
        let instructions = agent_instructions_value(agent.agent, &artifacts_directory);
        let mut arguments = Vec::new();
        if let Some(instructions) = &instructions {
            environment.push((AGENT_INSTRUCTIONS_VARIABLE, instructions));
            arguments.extend([
                "-c".into(),
                format!("developer_instructions={instructions}"),
            ]);
        }
        if let Some(prompt) = first_prompt {
            arguments.push(container.prompt(prompt));
        }
        // A closed Rex window can leave the old Docker command alive.
        if !agent.terminal_session_id.is_empty() {
            container
                .stop(agent.id)
                .await
                .map_err(StartError::Container)?;
        }
        let args = container
            .command(
                Path::new(worktree),
                &crate::services::agents::container::AgentCommand {
                    agent: agent.id,
                    resume: agent.agent_session_id.as_deref(),
                    environment: &environment,
                    arguments: &arguments,
                },
            )
            .await
            .map_err(StartError::Container)?;
        let created = rex
            .create_session_with_command(
                &label,
                &format!("{PORT_VARIABLE}={port}"),
                &project.repository_path,
                &environment,
                &args,
            )
            .await?;
        return Ok(StartedTerminal {
            session_id: created.session_id,
            block_id: Some(created.block_id),
        });
    }
    let artifacts_directory = project.artifacts_directory.trim();
    if !artifacts_directory.is_empty() {
        environment.push((ARTIFACTS_DIRECTORY_VARIABLE, artifacts_directory));
    }
    let instructions = agent_instructions_value(agent.agent, artifacts_directory);
    if let Some(instructions) = &instructions {
        environment.push((AGENT_INSTRUCTIONS_VARIABLE, instructions));
    }
    match agent.terminal {
        AgentTerminal::Tmux => {
            let tmux = &settings.tmux;
            let name = free_session_name(tmux, &label).await?;
            tmux.create_session(&name, &settings.shell, worktree, &environment)
                .await?;
            let started = async {
                tmux.show_session_in_window_title(&name).await?;
                tmux.send_command(&name, command).await
            }
            .await;
            if let Err(error) = started {
                let _ = tmux.kill_session(&name).await;
                return Err(error.into());
            }
            Ok(StartedTerminal {
                session_id: name,
                block_id: None,
            })
        }
        AgentTerminal::Rex => {
            let rex = settings.rex.as_ref().ok_or(StartError::RexMissing)?;
            let window_label = format!("{PORT_VARIABLE}={port}");
            let created = rex
                .create_session(&label, &window_label, worktree, &environment)
                .await?;
            if let Err(error) = rex.send_command(&created.block_id, command).await {
                let _ = rex.kill_session(&created.session_id).await;
                return Err(error.into());
            }
            Ok(StartedTerminal {
                session_id: created.session_id,
                block_id: Some(created.block_id),
            })
        }
    }
}

/// Ends the terminal an agent was started in: when its row could not be
/// written, and when it is stopped. Ending one that is gone does
/// nothing.
pub(crate) async fn stop_terminal(settings: &AgentSettings, agent: &Agent) {
    if agent.agent == AgentProgram::Codex
        && agent.terminal == AgentTerminal::Rex
        && let Some(container) = &settings.codex_container
        && let Err(error) = container.stop(agent.id).await
    {
        tracing::warn!(%error, "Could not check the development container during Stop");
    }
    let _ = match (agent.terminal, &settings.rex) {
        (AgentTerminal::Tmux, _) => settings
            .tmux
            .kill_session(&agent.terminal_session_id)
            .await
            .map_err(StartError::from),
        (AgentTerminal::Rex, Some(rex)) => rex
            .kill_session(&agent.terminal_session_id)
            .await
            .map_err(StartError::from),
        (AgentTerminal::Rex, None) => Err(StartError::RexMissing),
    };
}

/// An event applied: the answer, and the agent as it now stands.
struct Applied {
    answer: Answer,
    agent: Option<Agent>,
}

/// Applies the event in the transaction, on the server: checks its
/// fields and that the user sees the project, names the agent and its
/// terminal, picks its port and session id, starts the terminal, writes
/// the row, and records the answer. A device holds no agents, so applies
/// none. Agents are not changed yet, so an update is refused. The agent
/// starts with `first_prompt_file`'s text, when given.
async fn apply_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
    first_prompt_file: Option<&Path>,
) -> Result<Applied, AgentError> {
    if role == Role::Device {
        return rejected(event, "online_only", None);
    }
    if let Some(recorded) = app_events::get(tx, event.id).await? {
        let agent = app_agents::get(tx, event.row_id).await?;
        let server = agent.as_ref().map(table_row).transpose()?;
        return Ok(Applied {
            answer: recorded.answer(server),
            agent,
        });
    }
    if event.kind == EventKind::Update {
        return deleted_in(tx, role, user, event, settings).await;
    }
    if let Some(reason) = events::not_editable(&event.changes, CREATE_FIELDS) {
        return rejected(event, reason, None);
    }
    if let Some(existing) = app_agents::get(tx, event.row_id).await? {
        return rejected(event, "exists", Some(existing));
    }
    let now = now();
    let blank = Agent {
        id: event.row_id,
        project_id: Uuid::nil(),
        user_id: user.id,
        name: String::new(),
        agent: AgentProgram::Claude,
        terminal: AgentTerminal::Tmux,
        terminal_session_id: String::new(),
        terminal_block_id: None,
        agent_session_id: None,
        port: FIRST_PORT,
        inserted_at: event.row_inserted_at(now),
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    let asked = match blank.with_fields(&event.changes) {
        Ok(agent) => agent,
        Err(error) => return rejected(event, format!("invalid: {error}"), None),
    };
    let Some(project) = app_projects::get_visible(tx, user.id, asked.project_id).await? else {
        return rejected(event, "project_not_found", None);
    };
    let start = AgentStart {
        id: asked.id,
        name: &asked.name,
        agent: asked.agent,
        terminal: asked.terminal,
        inserted_at: asked.inserted_at,
        first_prompt_file,
    };
    let agent = match start_in(tx, role, user, &project, &start, settings).await? {
        Ok(agent) => agent,
        Err(refusal) => return rejected(event, refusal.reason(), None),
    };
    let recorded = async {
        let answer = Answer::applied(
            event.id,
            agent.version,
            Conflicts::new(),
            table_row(&agent)?,
        );
        events::record(tx, user.id, event, &answer).await?;
        Ok::<_, AgentError>(answer)
    }
    .await;
    match recorded {
        Ok(answer) => Ok(Applied {
            answer,
            agent: Some(agent),
        }),
        Err(error) => {
            stop_terminal(settings, &agent).await;
            Err(error)
        }
    }
}

/// What starting an agent takes, beside its project. A blank name is
/// `<agent> <n>`.
pub(crate) struct AgentStart<'a> {
    pub(crate) id: Uuid,
    pub(crate) name: &'a str,
    pub(crate) agent: AgentProgram,
    pub(crate) terminal: AgentTerminal,
    pub(crate) inserted_at: DateTime<Utc>,
    /// A file whose text the agent starts with, as its first prompt.
    pub(crate) first_prompt_file: Option<&'a Path>,
}

/// Why an agent was not started, as an event's refusal says it.
#[derive(Debug)]
pub(crate) enum StartRefusal {
    WorktreeMissing,
    Terminal(String),
    Invalid(String),
}

impl StartRefusal {
    /// The refusal's reason, as `refused` reads it.
    pub(crate) fn reason(&self) -> String {
        match self {
            StartRefusal::WorktreeMissing => "worktree_missing".to_string(),
            StartRefusal::Terminal(error) => format!("{TERMINAL_REFUSAL}{error}"),
            StartRefusal::Invalid(error) => format!("invalid: {error}"),
        }
    }
}

/// Starts an agent in the project's worktree, in the transaction, on
/// the server: names it, picks its port and session id, starts its
/// terminal with the agent's command, and writes its row. Records no
/// event: the caller's event is the one that started it. The terminal
/// is ended when the row can't be written.
pub(crate) async fn start_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    project: &Project,
    start: &AgentStart<'_>,
    settings: &AgentSettings,
) -> Result<Result<Agent, StartRefusal>, AgentError> {
    if !Path::new(&project.worktree_path).is_dir() {
        return Ok(Err(StartRefusal::WorktreeMissing));
    }
    let mut name = start.name.trim().to_string();
    if name.is_empty() {
        let count = app_agents::count_in_project(tx, project.id, start.agent).await?;
        name = default_name(start.agent, count);
    }
    let agent_session_id =
        (start.agent == AgentProgram::Claude).then(|| Uuid::now_v7().to_string());
    let now = now();
    let mut agent = Agent {
        id: start.id,
        project_id: project.id,
        user_id: user.id,
        name,
        agent: start.agent,
        terminal: start.terminal,
        terminal_session_id: String::new(),
        terminal_block_id: None,
        agent_session_id,
        port: lowest_free_port(&app_agents::list_live_ports(tx).await?),
        inserted_at: start.inserted_at,
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    let mut command = settings.command(
        agent.agent,
        agent.agent_session_id.as_deref(),
        &project.artifacts_directory,
    );
    let first_prompt = if let Some(file) = start.first_prompt_file {
        let prompt = match tokio::fs::read_to_string(file).await {
            Ok(prompt) => prompt,
            Err(error) => {
                return Ok(Err(StartRefusal::Terminal(format!(
                    "The initial prompt could not be read from {}: {error}",
                    file.display()
                ))));
            }
        };
        command.push_str(&format!(
            " \"$(cat {})\"",
            shell_quoted(&file.display().to_string())
        ));
        Some(prompt)
    } else {
        None
    };
    let started =
        match start_terminal(settings, &agent, project, &command, first_prompt.as_deref()).await {
            Ok(started) => started,
            Err(error) => return Ok(Err(StartRefusal::Terminal(error.to_string()))),
        };
    agent.terminal_session_id = started.session_id;
    agent.terminal_block_id = started.block_id;
    let started_agent = agent.clone();
    let accepted = match AcceptedAgent::new(agent) {
        Ok(accepted) => accepted,
        Err(error) => {
            stop_terminal(settings, &started_agent).await;
            return Ok(Err(StartRefusal::Invalid(error.to_string())));
        }
    };
    match app_agents::create(tx, role, accepted).await {
        Ok(agent) => Ok(Ok(agent)),
        Err(error) => {
            stop_terminal(settings, &started_agent).await;
            Err(error.into())
        }
    }
}

/// The text in single quotes, as a POSIX shell reads it whole.
fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Applies a delete, the one change an agent takes: sets its
/// `deleted_at`, after ending its terminal, which may be gone already.
/// The project must be one the user sees.
async fn deleted_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
) -> Result<Applied, AgentError> {
    if let Some(reason) = events::not_editable(&event.changes, DELETE_FIELDS) {
        return rejected(event, reason, None);
    }
    let deleting = event
        .changes
        .get("deleted_at")
        .is_some_and(|value| !value.is_null());
    if !deleting {
        return rejected(event, "not_editable", None);
    }
    let Some(agent) = app_agents::get_visible(tx, user.id, event.row_id).await? else {
        return rejected(event, "not_found", None);
    };
    stop_terminal(settings, &agent).await;
    let deleted = app_agents::delete(tx, role, agent.id, now()).await?;
    let answer = Answer::applied(
        event.id,
        deleted.version,
        Conflicts::new(),
        table_row(&deleted)?,
    );
    events::record(tx, user.id, event, &answer).await?;
    Ok(Applied {
        answer,
        agent: Some(deleted),
    })
}

fn rejected(
    event: &Event,
    reason: impl Into<String>,
    agent: Option<Agent>,
) -> Result<Applied, AgentError> {
    let server = agent.as_ref().map(table_row).transpose()?;
    Ok(Applied {
        answer: Answer::rejected(event.id, reason, server),
        agent,
    })
}

impl Agent {
    /// The agent with the fields written over it, not yet checked.
    fn with_fields(&self, changes: &Fields) -> Result<Agent, AgentError> {
        let mut all = json::object_fields(serde_json::to_value(self)?);
        for (name, value) in changes {
            all.insert(name.clone(), value.clone());
        }
        Ok(serde_json::from_value(Value::Object(all))?)
    }
}

/// Agents as an online table, see `online_tables`.
pub struct Online;

#[async_trait]
impl EventTable for Online {
    fn table(&self) -> &'static str {
        TABLE
    }

    fn mode(&self) -> Mode {
        Mode::Online
    }

    fn owner(&self) -> Owner {
        Owner::Parent {
            column: "project_id",
        }
    }

    async fn apply_in(
        &self,
        tx: &mut Transaction,
        role: Role,
        user: &User,
        event: &Event,
    ) -> Result<Answer, TableError> {
        if role == Role::Device {
            return Ok(Answer::rejected(event.id, "online_only", None));
        }
        let settings = AgentSettings::detected().await;
        Ok(apply_in(tx, role, user, event, settings, None)
            .await?
            .answer)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::Utc;

    use super::*;
    use crate::app::communities;
    use crate::app::community_settings::CommunitySettings;
    use crate::app::posts::tests::{personal, user};
    use crate::app::projects::ProjectNew;
    use crate::app::users;
    use crate::database::with_each_database;
    use crate::services::git_worktrees::tests::init_repository;
    use crate::services::rex::tests::FakeRex;
    use crate::services::tmux::tests::{TestServer, tmux_installed};
    use crate::services::web_server::{InProcess, OnlineRequests, WebServer};
    use crate::sync::SyncError;
    use crate::sync::tests::{device_of, user_with_token};

    /// The server in this process with the route a device reads agents
    /// at, as the web server answers it.
    struct ServerWithAgentRoutes(Deployment);

    #[async_trait]
    impl OnlineRequests for ServerWithAgentRoutes {
        async fn push(
            &self,
            token: &str,
            request: sync::PushRequest,
        ) -> Result<sync::PushResponse, SyncError> {
            OnlineRequests::push(&self.0, token, request).await
        }

        async fn get(&self, token: &str, path: &str) -> Result<Value, SyncError> {
            let server = &self.0;
            let user = users::get_by_token(server, token)
                .await
                .map_err(|_| SyncError::Unauthorized)?;
            let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let ["api", "projects", project_id, "agents"] = parts.as_slice() else {
                return Err(SyncError::Transport(format!("no route {path}")));
            };
            let project_id = Uuid::parse_str(project_id)
                .map_err(|error| SyncError::Malformed(error.to_string()))?;
            let agents = list(server, &user, project_id)
                .await
                .map_err(|error| SyncError::Refused(error.to_string()))?;
            serde_json::to_value(agents).map_err(|error| SyncError::Malformed(error.to_string()))
        }
    }

    /// Settings starting agents on the test's own tmux server, in
    /// `/bin/sh`, with `echo` for each agent, so nothing real starts.
    pub(crate) fn test_settings(server: &TestServer) -> AgentSettings {
        AgentSettings {
            tmux: server.tmux.clone(),
            rex: None,
            shell: "/bin/sh".to_string(),
            claude_command: "echo claude".to_string(),
            codex_container: None,
            codex_command: "echo codex".to_string(),
            claude_directory: None,
            codex_sessions_directory: None,
            terminal_app: TerminalApp::Terminal,
        }
    }

    /// A project of Alice's, with its worktree, in a repository in the
    /// folder.
    pub(crate) async fn project_in(
        deployment: &Deployment,
        alice: &User,
        folder: &Path,
    ) -> Project {
        let repository = init_repository(folder, "arc").await;
        let community = personal(deployment, alice).await;
        let settings = CommunitySettings {
            projects_repository_directories: vec![folder.display().to_string()],
            ..CommunitySettings::default()
        };
        let settings = serde_json::to_value(settings).expect("as JSON");
        communities::update_settings(deployment, alice, community, &settings)
            .await
            .expect("the settings");
        let new = ProjectNew {
            community_id: community,
            name: "Sign-in providers".to_string(),
            repository_path: repository.display().to_string(),
            branch: String::new(),
            base_branch: "main".to_string(),
            artifacts_directory: String::new(),
        };
        projects::create(deployment, alice, &new)
            .await
            .expect("a project")
    }

    pub(crate) fn new_agent(name: &str, agent: AgentProgram) -> AgentNew {
        AgentNew {
            name: name.to_string(),
            agent,
            terminal: AgentTerminal::Tmux,
        }
    }

    #[test]
    fn agents_terminals_available_offer_rex_first() {
        assert_eq!(
            terminals_available(true),
            [AgentTerminal::Rex, AgentTerminal::Tmux]
        );
        assert_eq!(terminals_available(false), [AgentTerminal::Tmux]);
    }

    #[tokio::test]
    async fn agents_create_in_rex_stores_its_session_and_block() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-rex");
            let fake = FakeRex::start();
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = AgentSettings {
                rex: Some(fake.rex.clone()),
                ..test_settings(&terminals)
            };
            let in_rex = AgentNew {
                terminal: AgentTerminal::Rex,
                ..new_agent("", AgentProgram::Claude)
            };

            let agent = create_with(&deployment, &alice, project.id, &in_rex, Some(settings))
                .await
                .expect("an agent");

            assert_eq!(agent.terminal, AgentTerminal::Rex);
            assert_eq!(agent.terminal_session_id, "session-1");
            assert_eq!(agent.terminal_block_id.as_deref(), Some("block-1"));
            let session_id = agent.agent_session_id.clone().expect("a session id");
            let calls = fake.calls();
            let started = format!(
                "--autostart=false --timeout 3s new sign-in-providers-claude-1 --cwd {} --window PORT=4001 --env PORT=4001 --env ARC_ARTIFACTS_DIRECTORY={} --env ARC_AGENT_INSTRUCTIONS=The artifacts directory of this project is {}",
                project.worktree_path, project.artifacts_directory, project.artifacts_directory
            );
            assert!(calls[0].starts_with(&started), "{}", calls[0]);
            assert!(calls[0].contains("A plan is a folder plans/"), "{}", calls[0]);
            assert_eq!(
                calls[1],
                format!(
                    "--autostart=false --timeout 3s send -b block-1 echo claude --session-id {session_id} --append-system-prompt \"$ARC_AGENT_INSTRUCTIONS\""
                )
            );
            assert!(
                calls[1].len() < 1024,
                "a new shell keeps at most 1024 bytes typed: {}",
                calls[1]
            );

            let without_rex = create_with(
                &deployment,
                &alice,
                project.id,
                &in_rex,
                Some(test_settings(&terminals)),
            )
            .await;
            assert!(
                matches!(&without_rex, Err(AgentError::Terminal(error)) if error.contains("Rex isn't installed")),
                "{without_rex:?}"
            );
        })
        .await;
    }

    #[tokio::test]
    async fn agents_codex_container_only_applies_to_its_repository_and_never_falls_back() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("folder");
            let terminals = TestServer::start("agents-container");
            let fake = FakeRex::start();
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let mut settings = AgentSettings {
                rex: Some(fake.rex.clone()),
                codex_container: Container::from_settings(|key| {
                    (key == "ARC_CODEX_REPOSITORY").then(|| project.repository_path.clone())
                }),
                ..test_settings(&terminals)
            };
            let new = AgentNew {
                terminal: AgentTerminal::Rex,
                ..new_agent("", AgentProgram::Codex)
            };
            let error = create_with(
                &deployment,
                &alice,
                project.id,
                &new,
                Some(settings.clone()),
            )
            .await
            .expect_err("no container configured");
            assert!(matches!(
                error, AgentError::Terminal(message) if message.contains("ARC_CODEX_CONTAINER")
            ));
            assert!(fake.calls().is_empty());
            settings.codex_container.as_mut().unwrap().repository = folder.path().join("other");
            create_with(&deployment, &alice, project.id, &new, Some(settings))
                .await
                .expect("host Codex");
            let typed = &fake.calls()[1];
            assert!(
                typed.contains("echo codex -c \"developer_instructions=$ARC_AGENT_INSTRUCTIONS\""),
                "{typed}"
            );
        })
        .await;
    }

    #[test]
    fn agents_default_name_and_port() {
        assert_eq!(default_name(AgentProgram::Claude, 0), "claude 1");
        assert_eq!(default_name(AgentProgram::Codex, 2), "codex 3");
        assert_eq!(lowest_free_port(&[]), 4001);
        assert_eq!(lowest_free_port(&[4001, 4003]), 4002);
    }

    #[tokio::test]
    async fn agents_first_prompt_reaches_host_and_container_commands() {
        with_each_database(|database| async move {
            use std::os::unix::fs::PermissionsExt;
            let folder = tempfile::tempdir().expect("folder");
            let terminals = TestServer::start("agents-first-prompt");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let canonical = std::fs::canonicalize(folder.path()).expect("canonical folder");
            let project = project_in(&deployment, &alice, &canonical).await;
            let prompt_file = folder.path().join("prompt 'quoted'.md");
            let marker = folder.path().join("must-not-exist");
            let prompt = format!(
                "Plan in {}/plans/research.\nCafé: \"quotes\", $HOME, $(touch {}).\n",
                project.repository_path,
                marker.display()
            )
            .repeat(300);
            std::fs::write(&prompt_file, &prompt).expect("saved prompt");
            let received = folder.path().join("received");
            let program = folder.path().join("agent");
            std::fs::write(
                &program,
                format!(
                    "#!/bin/sh\nprintf '%s\\0' \"$@\" > {}\n",
                    shell_quoted(&received.display().to_string())
                ),
            )
            .expect("argument recorder");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("executable");

            for in_container in [false, true] {
                let fake = FakeRex::start();
                let settings = AgentSettings {
                    rex: Some(fake.rex.clone()),
                    codex_command: shell_quoted(&program.display().to_string()),
                    codex_container: in_container.then(|| {
                        crate::services::agents::container::tests::test_container(
                            Path::new(&project.repository_path),
                            folder.path(),
                        )
                    }),
                    ..test_settings(&terminals)
                };
                let new = AgentNew {
                    name: "Research".into(),
                    agent: AgentProgram::Codex,
                    terminal: AgentTerminal::Rex,
                };
                let agent = create_with_first_prompt(
                    &deployment,
                    &alice,
                    project.id,
                    &new,
                    &prompt_file,
                    &settings,
                )
                .await
                .expect("started with a prompt");
                let calls = fake.arguments();
                if in_container {
                    assert_eq!(calls.len(), 1, "Docker owns the terminal directly");
                    let args = &calls[0];
                    let container = settings.codex_container.as_ref().expect("container");
                    assert_eq!(args.last(), Some(&container.prompt(&prompt)));
                    assert!(args.windows(2).any(|args| args == ["/bin/wrapper", "--"]));
                    assert!(args.contains(&format!("PORT={}", agent.port)));
                    assert!(args.contains(
                        &"ARC_ARTIFACTS_DIRECTORY=/work space/artifacts/sign-in-providers".into()
                    ));
                    let instructions = args
                        .iter()
                        .find(|arg| arg.starts_with("developer_instructions="))
                        .expect("Codex instructions");
                    assert!(instructions.contains("/work space/artifacts/sign-in-providers"));
                    assert!(instructions.contains("A plan is a folder plans/"));
                    assert!(!instructions.contains(&project.repository_path));
                } else {
                    let command = calls[1].last().expect("host shell command");
                    assert!(
                        command.len() < 1024,
                        "the prompt stays out of typed shell input"
                    );
                    let environment = calls[0]
                        .iter()
                        .find_map(|arg| arg.strip_prefix("ARC_AGENT_INSTRUCTIONS="))
                        .expect("host instructions");
                    assert!(environment.contains(&project.artifacts_directory));
                    let result = tokio::process::Command::new("/bin/sh")
                        .args(["-c", command])
                        .env(AGENT_INSTRUCTIONS_VARIABLE, environment)
                        .output()
                        .await
                        .expect("run host command");
                    assert!(result.status.success(), "{:?}", result.stderr);
                    let arguments = std::fs::read_to_string(&received).expect("received arguments");
                    assert_eq!(
                        arguments.trim_end_matches('\0').split('\0').next_back(),
                        Some(prompt.trim_end_matches('\n'))
                    );
                }
                assert!(
                    !marker.exists(),
                    "prompt text is never executed as shell code"
                );
            }
        })
        .await;
    }

    #[tokio::test]
    async fn agents_first_prompt_read_failure_opens_no_terminal() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("folder");
            let terminals = TestServer::start("agents-prompt-missing");
            let fake = FakeRex::start();
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = AgentSettings {
                rex: Some(fake.rex.clone()),
                ..test_settings(&terminals)
            };
            let new = AgentNew {
                terminal: AgentTerminal::Rex,
                ..new_agent("Research", AgentProgram::Codex)
            };
            let missing = folder.path().join("missing.md");
            let error =
                create_with_first_prompt(&deployment, &alice, project.id, &new, &missing, &settings)
                    .await
                    .expect_err("missing prompt");
            assert!(matches!(
                error,
                AgentError::Terminal(message) if message.contains("initial prompt could not be read")
            ));
            assert!(fake.calls().is_empty());
            let agents = list(&deployment, &alice, project.id).await.expect("agents");
            assert!(agents.is_empty());
        })
        .await;
    }

    #[test]
    fn agents_session_name_for_reads_as_project_and_agent() {
        let now = Utc::now();
        let project = Project {
            id: Uuid::now_v7(),
            community_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            name: "Sign-in providers".to_string(),
            repository_path: "/code/arc".to_string(),
            branch: "sign-in-providers".to_string(),
            base_branch: "main".to_string(),
            worktree_path: "/code/arc/.worktrees/sign-in-providers".to_string(),
            artifacts_directory: "/code/arc/artifacts".to_string(),
            status: app_projects::ProjectStatus::Active,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        };
        assert_eq!(
            session_name_for(&project, "claude 1"),
            "sign-in-providers-claude-1"
        );
        assert_eq!(session_name_for(&project, "¿?"), "sign-in-providers");
        let long = Project {
            name: "word ".repeat(30),
            ..project
        };
        let name = session_name_for(&long, "Review for bugs");
        assert!(name.len() <= tmux::MAX_SESSION_NAME_LENGTH, "{name}");
        assert!(!name.ends_with('-'), "{name}");
        assert!(tmux::validate_session_name(&name).is_ok());
    }

    #[tokio::test]
    async fn agents_create_starts_the_terminal_in_the_worktree_and_lists_it() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-create");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);

            let first = create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(settings.clone()),
            )
            .await
            .expect("an agent");
            let second = create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent(" Review for bugs ", AgentProgram::Codex),
                Some(settings.clone()),
            )
            .await
            .expect("another agent");

            assert_eq!(first.name, "claude 1");
            assert_eq!(first.terminal, AgentTerminal::Tmux);
            assert_eq!(first.terminal_session_id, "sign-in-providers-claude-1");
            assert_eq!(first.port, 4001);
            let session_id = first.agent_session_id.clone().expect("a session id");
            let screen = terminals
                .tmux
                .capture_pane_showing(&first.terminal_session_id, &session_id)
                .await;
            assert!(
                screen.contains(&format!("claude --session-id {session_id}")),
                "screen was: {screen}"
            );
            let port = terminals
                .tmux
                .get_environment_variable(&first.terminal_session_id, "PORT")
                .await;
            assert_eq!(port, Ok(Some("4001".to_string())));
            let panes = terminals.tmux.list_panes().await.expect("panes");
            let pane = panes
                .iter()
                .find(|pane| pane.session_name == first.terminal_session_id)
                .expect("the agent's pane");
            let worktree = std::fs::canonicalize(&project.worktree_path).expect("the worktree");
            assert_eq!(Path::new(&pane.current_path), worktree);

            assert_eq!(second.name, "Review for bugs");
            assert_eq!(second.agent, AgentProgram::Codex);
            assert_eq!(second.agent_session_id, None);
            assert_eq!(second.port, 4002);
            assert_eq!(
                second.terminal_session_id,
                "sign-in-providers-review-for-bugs"
            );
            let listed = list(&deployment, &alice, project.id).await.expect("listed");
            assert_eq!(listed, [second, first]);
        })
        .await;
    }

    #[tokio::test]
    async fn agents_delete_ends_the_terminal_and_hides_the_agent() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-delete");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);
            let mut started = Vec::new();
            for name in ["first", "second"] {
                let new = new_agent(name, AgentProgram::Claude);
                let agent = create_with(
                    &deployment,
                    &alice,
                    project.id,
                    &new,
                    Some(settings.clone()),
                )
                .await
                .expect("an agent");
                started.push(agent);
            }
            let [first, second] = started.as_slice() else {
                panic!("two agents");
            };

            let stranger = delete_with(&deployment, &bob, first.id, Some(settings.clone())).await;
            assert!(matches!(stranger, Err(AgentError::NotFound { .. })));
            delete_with(&deployment, &alice, first.id, Some(settings.clone()))
                .await
                .expect("stopped");

            let tmux = &terminals.tmux;
            assert_eq!(
                tmux.has_session(&first.terminal_session_id).await,
                Ok(false)
            );
            assert_eq!(
                tmux.has_session(&second.terminal_session_id).await,
                Ok(true)
            );
            let listed = list(&deployment, &alice, project.id).await.expect("listed");
            assert_eq!(listed, std::slice::from_ref(second));
            let gone = get(&deployment, &alice, first.id).await;
            assert!(matches!(gone, Err(AgentError::NotFound { .. })));

            tmux.kill_session(&second.terminal_session_id)
                .await
                .expect("killed");
            delete_with(&deployment, &alice, second.id, Some(settings.clone()))
                .await
                .expect("stopped with its terminal gone");
            let next = create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(settings.clone()),
            )
            .await
            .expect("another agent");
            assert_eq!(next.port, 4001, "a stopped agent's port is free again");
        })
        .await;
    }

    #[tokio::test]
    async fn agents_create_numbers_a_taken_session_name_and_refuses_a_stranger() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-taken");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);
            let new = new_agent("Reviewer", AgentProgram::Claude);

            let first = create_with(
                &deployment,
                &alice,
                project.id,
                &new,
                Some(settings.clone()),
            )
            .await
            .expect("an agent");
            let again = create_with(
                &deployment,
                &alice,
                project.id,
                &new,
                Some(settings.clone()),
            )
            .await
            .expect("one more of that name");
            assert_eq!(first.terminal_session_id, "sign-in-providers-reviewer");
            assert_eq!(again.terminal_session_id, "sign-in-providers-reviewer-2");

            let stranger =
                create_with(&deployment, &bob, project.id, &new, Some(settings.clone())).await;
            assert!(matches!(stranger, Err(AgentError::ProjectNotFound)));
            assert!(
                list(&deployment, &bob, project.id)
                    .await
                    .expect("listed")
                    .is_empty()
            );
            let sessions = terminals.tmux.list_sessions().await.expect("sessions");
            assert_eq!(sessions.len(), 2);
        })
        .await;
    }

    #[tokio::test]
    async fn agents_on_a_device_are_asked_of_the_server() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-device");
            let server = Deployment::new(database, Role::Server);
            let (alice, token) = user_with_token(&server, "alice@example.com").await;
            let project = project_in(&server, &alice, folder.path()).await;
            let agent = create_with(
                &server,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(test_settings(&terminals)),
            )
            .await
            .expect("an agent");
            let device = device_of(&alice, &token)
                .await
                .with_web_server(WebServer::new(ServerWithAgentRoutes(server.clone())));
            sync::run(&device, &InProcess { server: &server })
                .await
                .expect("a sync");

            assert_eq!(
                list(&device, &alice, project.id).await.expect("listed"),
                [agent]
            );

            sync::set_offline(&device, true).await.expect("offline");
            let error = list(&device, &alice, project.id)
                .await
                .expect_err("offline");
            assert!(matches!(
                error,
                AgentError::OnlineRead(OnlineReadError::NotConnected)
            ));
        })
        .await;
    }

    #[tokio::test]
    async fn agents_online_refuses_an_event_on_a_device() {
        with_each_database(|database| async move {
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let event = Event::create(
                TABLE,
                Uuid::now_v7(),
                json::object_fields(
                    json!({ "project_id": Uuid::now_v7(), "name": "", "agent": "claude" }),
                ),
                now(),
            );
            let mut tx = deployment.begin().await.expect("a transaction");
            let answer = Online
                .apply_in(&mut tx, Role::Device, &alice, &event)
                .await
                .expect("an answer");
            assert_eq!(answer.status, AnswerStatus::Rejected);
            assert_eq!(answer.reason.as_deref(), Some("online_only"));
        })
        .await;
    }
}
