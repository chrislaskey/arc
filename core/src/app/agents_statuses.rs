//! The live status of a project's agents, looked up on the server's
//! machine and never stored, see `docs/suggestions/arc-agents.md`. An
//! agent's terminal is found by the ids its row keeps: tmux's session
//! name, or Rex's block id. The agent's process is the `claude` or
//! `codex` on that terminal, and Claude Code reports its own status in
//! its status file. A device asks the server.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings};
use crate::data::app_agents::{self, Agent, AgentProgram, AgentTerminal};
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::{claude_code, claude_code_transcript, codex, codex_transcript};
use crate::services::processes::{self, Process};
use crate::services::rex::Foreground;
use crate::services::tmux::Pane;
use crate::sync::online_reads;

/// What an agent is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    /// Working on a prompt, or running a command.
    Busy,
    /// Done, waiting for the next prompt.
    Idle,
    /// Running, but reporting no status (Codex, or a Claude Code that
    /// has not written its status yet).
    Running,
    /// The terminal runs, but the agent has exited.
    NoAgent,
    /// The terminal is gone, as after a restart.
    Stopped,
    /// The terminal could not be asked, as when Rex isn't running.
    Unknown,
}

/// An agent's status, as the pages show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentLiveStatus {
    pub agent_id: Uuid,
    pub status: AgentStatus,
    /// When the agent last changed its status, in milliseconds since the
    /// Unix epoch, when it says.
    pub status_updated_at: Option<u64>,
    /// The agent's current session id, when it says: Claude Code's
    /// changes after a `/clear`.
    pub agent_session_id: Option<String>,
    /// The start of its latest prompt or answer, when its transcript has
    /// one.
    pub last_message: Option<String>,
}

/// The live status of each of the project's agents, newest first.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Vec<AgentLiveStatus>, AgentError> {
    if agents::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/agents/statuses");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let listed = agents::list(deployment, user, project_id).await?;
    let settings = AgentSettings::for_project(deployment, user, project_id).await?;
    let statuses = list_for(&listed, &settings).await;
    keep_session_ids(deployment, &listed, &statuses).await?;
    Ok(statuses)
}

/// Keeps each agent's session id that its status reports, when its row
/// has another or none: Codex's once found, Claude Code's after a
/// `/clear`, so its transcript is found, and Continue resumes it, once
/// it has stopped.
pub(crate) async fn keep_session_ids(
    deployment: &Deployment,
    agents: &[Agent],
    statuses: &[AgentLiveStatus],
) -> Result<(), AgentError> {
    let changed: Vec<(&Agent, &str)> = agents
        .iter()
        .filter_map(|agent| {
            let status = statuses.iter().find(|status| status.agent_id == agent.id)?;
            let reported = status.agent_session_id.as_deref()?;
            (agent.agent_session_id.as_deref() != Some(reported)).then_some((agent, reported))
        })
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let mut tx = deployment.begin().await?;
    for (agent, session_id) in changed {
        app_agents::update_agent_session_id(&mut tx, deployment.role, agent.id, session_id).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// What was found of an agent's terminal.
enum TerminalFound {
    /// It isn't there.
    Gone,
    /// It could not be asked.
    Unknown,
    /// A tmux session, with its panes.
    Tmux(Vec<Pane>),
    /// A Rex terminal, with what runs in its foreground, if anything.
    Rex(Option<Foreground>),
}

/// The live status of each agent, with the settings given. The panes,
/// the processes and Rex's terminals are listed once for them all.
pub(crate) async fn list_for(agents: &[Agent], settings: &AgentSettings) -> Vec<AgentLiveStatus> {
    if agents.is_empty() {
        return Vec::new();
    }
    let processes = processes::list()
        .await
        .inspect_err(|error| tracing::debug!(%error, "The processes couldn't be listed"))
        .ok();
    let any_in = |terminal| agents.iter().any(|agent| agent.terminal == terminal);
    let panes = if any_in(AgentTerminal::Tmux) {
        settings
            .tmux
            .list_panes()
            .await
            .inspect_err(|error| tracing::debug!(%error, "tmux's panes couldn't be listed"))
            .ok()
    } else {
        None
    };
    let rex_terminals = match (&settings.rex, any_in(AgentTerminal::Rex)) {
        (Some(rex), true) => rex
            .list_terminals()
            .await
            .inspect_err(|error| tracing::debug!(%error, "Rex's terminals couldn't be listed"))
            .ok(),
        _ => None,
    };

    let mut statuses = Vec::new();
    for agent in agents {
        let found = match agent.terminal {
            AgentTerminal::Tmux => match &panes {
                None => TerminalFound::Unknown,
                Some(panes) => {
                    let in_session: Vec<Pane> = panes
                        .iter()
                        .filter(|pane| pane.session_name == agent.terminal_session_id)
                        .cloned()
                        .collect();
                    if in_session.is_empty() {
                        TerminalFound::Gone
                    } else {
                        TerminalFound::Tmux(in_session)
                    }
                }
            },
            AgentTerminal::Rex => {
                let block_id = agent.terminal_block_id.as_deref().unwrap_or_default();
                match (&settings.rex, &rex_terminals) {
                    (Some(rex), Some(terminals)) => {
                        if terminals
                            .iter()
                            .any(|terminal| terminal.block_id == block_id)
                        {
                            match rex.get_foreground(block_id).await {
                                Ok(foreground) => TerminalFound::Rex(foreground),
                                Err(_) => TerminalFound::Unknown,
                            }
                        } else {
                            TerminalFound::Gone
                        }
                    }
                    _ => TerminalFound::Unknown,
                }
            }
        };
        let mut status = match &processes {
            Some(processes) => status_of(agent, &found, processes, settings).await,
            None => unknown(agent),
        };
        status.last_message = last_message(agent, &status, settings).await;
        statuses.push(status);
    }
    statuses
}

/// Where an agent's process runs, to type a prompt into.
pub(crate) struct AgentProcess {
    pub pid: u32,
    /// The tmux pane it runs in, like `%60`; none in Rex.
    pub tmux_pane_id: Option<String>,
}

/// The agent's process on its terminal, if it runs there.
pub(crate) async fn agent_process(
    agent: &Agent,
    settings: &AgentSettings,
) -> Result<AgentProcess, AgentError> {
    let terminal_error = |error: String| AgentError::Terminal(error);
    let processes = processes::list()
        .await
        .map_err(|error| terminal_error(error.to_string()))?;
    match agent.terminal {
        AgentTerminal::Tmux => {
            let panes: Vec<Pane> = settings
                .tmux
                .list_panes()
                .await
                .map_err(|error| terminal_error(error.to_string()))?
                .into_iter()
                .filter(|pane| pane.session_name == agent.terminal_session_id)
                .collect();
            if panes.is_empty() {
                return Err(AgentError::TerminalGone);
            }
            let process =
                process_in_panes(agent.agent, &panes, &processes).ok_or(AgentError::NotRunning)?;
            let pane = panes
                .iter()
                .find(|pane| process.tty.as_deref() == Some(pane.tty.as_str()))
                .ok_or(AgentError::NotRunning)?;
            Ok(AgentProcess {
                pid: process.pid,
                tmux_pane_id: Some(pane.id.clone()),
            })
        }
        AgentTerminal::Rex => {
            let rex = settings
                .rex
                .as_ref()
                .ok_or_else(|| terminal_error("Rex isn't installed on the server".to_string()))?;
            let block_id = agent.terminal_block_id.as_deref().unwrap_or_default();
            let foreground = rex
                .get_foreground(block_id)
                .await
                .map_err(|_| AgentError::TerminalGone)?
                .ok_or(AgentError::NotRunning)?;
            let process = processes
                .iter()
                .find(|process| process.pid == foreground.pid)
                .ok_or(AgentError::NotRunning)?;
            if let Some(container) = container_for(agent, process, settings) {
                container
                    .session(agent.id)
                    .await
                    .map_err(AgentError::Terminal)?
                    .ok_or(AgentError::NotRunning)?;
            } else if !runs(agent.agent, process) {
                return Err(AgentError::NotRunning);
            }
            Ok(AgentProcess {
                pid: process.pid,
                tmux_pane_id: None,
            })
        }
    }
}

/// The session id the agent's transcript is named by: the one its
/// status reports, else the one it was started with.
pub(crate) fn transcript_session_id(agent: &Agent, status: &AgentLiveStatus) -> Option<String> {
    status
        .agent_session_id
        .clone()
        .or_else(|| agent.agent_session_id.clone())
}

/// The start of the agent's latest message, read in a blocking task.
async fn last_message(
    agent: &Agent,
    status: &AgentLiveStatus,
    settings: &AgentSettings,
) -> Option<String> {
    let session_id = transcript_session_id(agent, status)?;
    let read = match agent.agent {
        AgentProgram::Claude => {
            let projects = claude_code::projects_directory(settings.claude_directory.as_ref()?);
            tokio::task::spawn_blocking(move || {
                claude_code_transcript::read_last_message(&projects, &session_id)
            })
            .await
        }
        AgentProgram::Codex => {
            let sessions = settings.codex_sessions_directory.clone()?;
            tokio::task::spawn_blocking(move || {
                codex_transcript::read_last_message(&sessions, &session_id)
            })
            .await
        }
    };
    read.ok().flatten()
}

fn unknown(agent: &Agent) -> AgentLiveStatus {
    AgentLiveStatus {
        agent_id: agent.id,
        status: AgentStatus::Unknown,
        status_updated_at: None,
        agent_session_id: None,
        last_message: None,
    }
}

fn container_for<'a>(
    agent: &Agent,
    process: &Process,
    settings: &'a AgentSettings,
) -> Option<&'a crate::services::agents::container::Container> {
    if agent.agent == AgentProgram::Codex
        && agent.terminal == AgentTerminal::Rex
        && process.name == "docker"
    {
        return settings.codex_container.as_ref();
    }
    None
}

/// The agent's status from its terminal, its process in it, and, for
/// Claude Code, its status file.
async fn status_of(
    agent: &Agent,
    found: &TerminalFound,
    processes: &[Process],
    settings: &AgentSettings,
) -> AgentLiveStatus {
    let shown = |status| AgentLiveStatus {
        agent_id: agent.id,
        status,
        status_updated_at: None,
        agent_session_id: None,
        last_message: None,
    };
    let process = match found {
        TerminalFound::Gone => return shown(AgentStatus::Stopped),
        TerminalFound::Unknown => return shown(AgentStatus::Unknown),
        TerminalFound::Tmux(panes) => process_in_panes(agent.agent, panes, processes),
        TerminalFound::Rex(foreground) => foreground.as_ref().and_then(|foreground| {
            processes
                .iter()
                .find(|process| process.pid == foreground.pid)
        }),
    };
    let Some(process) = process else {
        return shown(AgentStatus::NoAgent);
    };
    if agent.agent == AgentProgram::Codex {
        let session = if let Some(container) = container_for(agent, process, settings) {
            match container.session(agent.id).await {
                Ok(Some(session)) => session,
                Ok(None) => return shown(AgentStatus::NoAgent),
                Err(_) => return shown(AgentStatus::Unknown),
            }
        } else if process.is_codex() {
            let Some(session) = codex::read_session(process.pid).await else {
                return shown(AgentStatus::Running);
            };
            session
        } else {
            return shown(AgentStatus::NoAgent);
        };
        return AgentLiveStatus {
            agent_id: agent.id,
            status: if session.updated_at.is_none() {
                AgentStatus::Running
            } else if session.busy {
                AgentStatus::Busy
            } else {
                AgentStatus::Idle
            },
            status_updated_at: session.updated_at,
            agent_session_id: session.session_id,
            last_message: None,
        };
    }
    if !process.is_claude_code() {
        return shown(AgentStatus::NoAgent);
    }
    let Some(directory) = &settings.claude_directory else {
        return shown(AgentStatus::Running);
    };
    let sessions = claude_code::sessions_directory(directory);
    let Some(session) = claude_code::read_session(&sessions, process.pid).await else {
        return shown(AgentStatus::Running);
    };
    AgentLiveStatus {
        agent_id: agent.id,
        status: claude_code_status(session.status.as_deref()),
        status_updated_at: session.status_updated_at,
        agent_session_id: session.session_id,
        last_message: None,
    }
}

/// Claude Code's own status: `busy` and `shell` (running a command) are
/// busy, `idle` is idle.
fn claude_code_status(reported: Option<&str>) -> AgentStatus {
    match reported {
        Some("busy" | "shell") => AgentStatus::Busy,
        Some("idle") => AgentStatus::Idle,
        _ => AgentStatus::Running,
    }
}

fn runs(agent: AgentProgram, process: &Process) -> bool {
    match agent {
        AgentProgram::Claude => process.is_claude_code(),
        AgentProgram::Codex => process.is_codex(),
    }
}

/// The agent's process on one of the session's panes' ttys, the one in
/// the foreground first.
fn process_in_panes<'a>(
    agent: AgentProgram,
    panes: &[Pane],
    processes: &'a [Process],
) -> Option<&'a Process> {
    let on_panes = |process: &&Process| {
        runs(agent, process)
            && panes
                .iter()
                .any(|pane| process.tty.as_deref() == Some(pane.tty.as_str()))
    };
    processes
        .iter()
        .filter(on_panes)
        .find(|process| process.in_foreground)
        .or_else(|| processes.iter().find(on_panes))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::app::agents::tests::{new_agent, project_in, test_settings};
    use crate::app::posts::tests::user;
    use crate::database::with_each_database;
    use crate::deployment::Role;
    use crate::services::processes::tests::process_of;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    fn pane_on(tty: &str) -> Pane {
        Pane {
            session_name: "arc-claude-1".to_string(),
            window_index: 0,
            window_name: "zsh".to_string(),
            window_active: true,
            id: "%60".to_string(),
            index: 0,
            active: true,
            pid: 1,
            tty: tty.to_string(),
            dead: false,
            current_command: "claude".to_string(),
            current_path: "/code".to_string(),
        }
    }

    fn agent(program: AgentProgram) -> Agent {
        let now = chrono::Utc::now();
        Agent {
            id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            name: "claude 1".to_string(),
            agent: program,
            terminal: AgentTerminal::Tmux,
            terminal_session_id: "arc-claude-1".to_string(),
            terminal_block_id: None,
            agent_session_id: None,
            port: 4001,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    fn settings_reading(directory: PathBuf) -> AgentSettings {
        let server = TestServer::start("statuses-unused");
        AgentSettings {
            claude_directory: Some(directory),
            ..test_settings(&server)
        }
    }

    #[test]
    fn agents_statuses_claude_code_status() {
        assert_eq!(claude_code_status(Some("busy")), AgentStatus::Busy);
        assert_eq!(claude_code_status(Some("shell")), AgentStatus::Busy);
        assert_eq!(claude_code_status(Some("idle")), AgentStatus::Idle);
        assert_eq!(claude_code_status(None), AgentStatus::Running);
    }

    #[tokio::test]
    async fn agents_statuses_status_of_reads_the_agent_on_its_pane() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::create_dir_all(folder.path().join("sessions")).expect("made");
        std::fs::write(
            folder.path().join("sessions/39100.json"),
            r#"{"pid":39100,"sessionId":"after-clear","status":"idle","statusUpdatedAt":17}"#,
        )
        .expect("written");
        let settings = settings_reading(folder.path().to_path_buf());
        let processes = [
            process_of("45380 45306 45380 39100 ttys035 Ss 0.0 -zsh"),
            process_of(
                "39100 45380 39100 39100 ttys035 S+ 1.0 /Users/me/.local/share/claude/versions/2.1.309",
            ),
            process_of("61200 61199 61199 61199 ttys004 S+ 1.0 codex"),
        ];
        let claude = agent(AgentProgram::Claude);
        let on_pane = TerminalFound::Tmux(vec![pane_on("ttys035")]);

        let status = status_of(&claude, &on_pane, &processes, &settings).await;
        assert_eq!(status.status, AgentStatus::Idle);
        assert_eq!(status.status_updated_at, Some(17));
        assert_eq!(status.agent_session_id.as_deref(), Some("after-clear"));

        let codex = agent(AgentProgram::Codex);
        let status = status_of(&codex, &on_pane, &processes, &settings).await;
        assert_eq!(
            status.status,
            AgentStatus::NoAgent,
            "codex is on another tty"
        );
        let elsewhere = TerminalFound::Tmux(vec![pane_on("ttys004")]);
        let status = status_of(&codex, &elsewhere, &processes, &settings).await;
        assert_eq!(status.status, AgentStatus::Running);

        let in_rex = TerminalFound::Rex(Some(Foreground {
            pid: 39100,
            name: "2.1.309".to_string(),
            cwd: "/code".to_string(),
        }));
        let status = status_of(&claude, &in_rex, &processes, &settings).await;
        assert_eq!(status.status, AgentStatus::Idle);
        let empty_rex = TerminalFound::Rex(None);
        let status = status_of(&claude, &empty_rex, &processes, &settings).await;
        assert_eq!(status.status, AgentStatus::NoAgent);
        let gone = status_of(&claude, &TerminalFound::Gone, &processes, &settings).await;
        assert_eq!(gone.status, AgentStatus::Stopped);
    }

    #[tokio::test]
    async fn agents_statuses_list_for_started_and_stopped_terminals() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-statuses");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);
            let mut started = Vec::new();
            for name in ["first", "second"] {
                let new = new_agent(name, AgentProgram::Claude);
                let agent = agents::create_with(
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
            terminals
                .tmux
                .kill_session(&started[0].terminal_session_id)
                .await
                .expect("killed");

            let listed = agents::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            let statuses = list_for(&listed, &settings).await;

            let status_of = |agent: &Agent| {
                statuses
                    .iter()
                    .find(|status| status.agent_id == agent.id)
                    .map(|status| status.status)
            };
            assert_eq!(status_of(&started[0]), Some(AgentStatus::Stopped));
            assert_eq!(
                status_of(&started[1]),
                Some(AgentStatus::NoAgent),
                "echo ran, no claude"
            );
        })
        .await;
    }
}
