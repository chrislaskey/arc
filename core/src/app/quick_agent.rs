//! The Quick Agent: one coding agent that is always running on the
//! server's machine, for quick questions outside any project. The Mac
//! app's shortcut opens a small window on it, see
//! `docs/design/quick-agent.md`. It is no row of `app_agents`: its
//! settings and its terminal's ids are kept in the server's own
//! `device_settings`, under keys of its own. It runs in a Rex session
//! labelled `Arc` when Rex is installed, else in a tmux session named
//! `arc-quick-agent`. It starts in the working directory, by default
//! `~/.arc`, not the home directory, where Claude Code asks again at each
//! start whether to trust the folder. It keeps the files pasted to it in
//! its files directory, by default `~/.arc/quick-agent`, which it is told
//! of. Both are created when missing.
//!
//! The server starts it the first time the window asks for it, and from
//! then on `QuickAgentKeeper` starts it again whenever its terminal is
//! gone, as after a restart, resuming its session for `claude` and
//! `codex`. Its status, messages and prompts are a project agent's, see
//! `agents_statuses`, `agents_messages` and `agents_prompts`. A device
//! asks the server.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings, StartError, StartedTerminal};
use crate::app::agents_statuses::{self, AgentLiveStatus, AgentStatus};
use crate::app::server_state::ServerState;
use crate::data::app_agents::{Agent, AgentProgram, AgentTerminal};
use crate::data::app_users::User;
use crate::data::device_settings;
use crate::deployment::{Deployment, Role};
use crate::server_tasks::{ServerTask, TaskFailure};
use crate::sync::online_reads;

/// The key of its settings in the server's `device_settings`.
const SETTINGS_KEY: &str = "quick_agent_settings";
/// The key of its terminal's ids in the server's `device_settings`.
const TERMINAL_KEY: &str = "quick_agent_terminal";
/// The Rex session it runs in.
pub const REX_SESSION_LABEL: &str = "Arc";
/// The Rex window it runs in.
const REX_WINDOW_LABEL: &str = "Quick agent";
/// The tmux session it runs in, numbered when the name is taken.
pub const TMUX_SESSION_NAME: &str = "arc-quick-agent";
/// The variable its files directory is set in.
const FILES_DIRECTORY_VARIABLE: &str = "ARC_QUICK_AGENT_DIRECTORY";
/// The working directory it starts in when none is set.
const DEFAULT_WORKING_DIRECTORY: &str = "~/.arc";
/// The files directory it keeps when none is set.
const DEFAULT_FILES_DIRECTORY: &str = "~/.arc/quick-agent";
/// How often the keeper looks for its terminal.
const KEEP_RUNNING_EVERY: Duration = Duration::from_secs(10);
/// The name its status and messages carry.
const NAME: &str = "Quick agent";

/// The command it starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickAgentCommand {
    /// Claude Code, as the server runs `claude` for project agents.
    #[default]
    Claude,
    /// OpenAI's Codex CLI.
    Codex,
    /// The command in `custom_command`, typed in as it is.
    Custom,
}

/// What the settings page sets, kept on the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickAgentSettings {
    pub command: QuickAgentCommand,
    /// The command typed in when `command` is `Custom`.
    pub custom_command: String,
    /// Where its terminal starts, a full path or one from `~`.
    pub working_directory: String,
    /// Where the files pasted to it are saved, a full path or one from
    /// `~`.
    pub files_directory: String,
}

impl Default for QuickAgentSettings {
    fn default() -> QuickAgentSettings {
        QuickAgentSettings {
            command: QuickAgentCommand::Claude,
            custom_command: String::new(),
            working_directory: DEFAULT_WORKING_DIRECTORY.to_string(),
            files_directory: DEFAULT_FILES_DIRECTORY.to_string(),
        }
    }
}

/// The terminal it was last started in, kept on the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickAgentTerminal {
    /// The command it was started with.
    pub command: QuickAgentCommand,
    /// The agent that command runs, to find its process and transcript.
    pub program: AgentProgram,
    pub terminal: AgentTerminal,
    /// tmux's session name, or Rex's session id.
    pub terminal_session_id: String,
    /// Rex's block id; none for tmux.
    pub terminal_block_id: Option<String>,
    /// The agent's own session id: chosen by Arc for Claude Code, found
    /// later for Codex, and the new one after a `/clear`.
    pub agent_session_id: Option<String>,
    pub started_at: DateTime<Utc>,
}

/// What the settings page shows: the settings, and the terminal it runs
/// in with its status, once started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickAgent {
    pub settings: QuickAgentSettings,
    pub terminal: Option<QuickAgentTerminal>,
    pub status: Option<AgentLiveStatus>,
}

/// Keeps a start from running beside another, so it starts once.
#[derive(Debug, Default)]
pub struct QuickAgentStarts {
    lock: Mutex<()>,
}

/// Its settings and status.
pub async fn get(deployment: &Deployment, _user: &User) -> Result<QuickAgent, AgentError> {
    if agents::asks_the_server(deployment).await? {
        return Ok(online_reads::get(deployment, "/api/quick_agent").await?);
    }
    get_with(deployment, &agent_settings().await).await
}

/// Saves its settings. They are used the next time it starts, as by
/// Restart.
pub async fn update(
    deployment: &Deployment,
    _user: &User,
    settings: &QuickAgentSettings,
) -> Result<QuickAgent, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let checked = checked(settings)?;
    let mut tx = deployment.begin().await?;
    device_settings::set(&mut tx, SETTINGS_KEY, &checked)
        .await
        .map_err(|error| AgentError::Invalid(error.to_string()))?;
    tx.commit().await?;
    get_with(deployment, &agent_settings().await).await
}

/// `update`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn update_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    settings: &QuickAgentSettings,
) -> Result<QuickAgent, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(settings)?;
    let answer = server
        .json(
            reqwest::Method::PUT,
            &token,
            "/api/quick_agent",
            Some(&body),
        )
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// The settings the server uses for it: its own, without the
/// container that is only for one repository's Codex agents.
pub(crate) async fn agent_settings() -> AgentSettings {
    AgentSettings {
        codex_container: None,
        ..AgentSettings::detected().await.clone()
    }
}

/// `get`, with the terminal settings given.
pub(crate) async fn get_with(
    deployment: &Deployment,
    agent_settings: &AgentSettings,
) -> Result<QuickAgent, AgentError> {
    let settings = settings_get(deployment).await?;
    let terminal = terminal_get(deployment).await?;
    let status = match &terminal {
        Some(terminal) => Some(status_of(terminal, agent_settings).await),
        None => None,
    };
    Ok(QuickAgent {
        settings,
        terminal,
        status,
    })
}

/// The settings with blanks trimmed, or why they can't be used.
fn checked(settings: &QuickAgentSettings) -> Result<QuickAgentSettings, AgentError> {
    let trimmed = QuickAgentSettings {
        command: settings.command,
        custom_command: settings.custom_command.trim().to_string(),
        working_directory: settings.working_directory.trim().to_string(),
        files_directory: settings.files_directory.trim().to_string(),
    };
    if trimmed.command == QuickAgentCommand::Custom && trimmed.custom_command.is_empty() {
        return Err(AgentError::Invalid(
            "a custom command can't be blank".to_string(),
        ));
    }
    for directory in [&trimmed.working_directory, &trimmed.files_directory] {
        if !is_full_path(directory) {
            return Err(AgentError::Invalid(format!(
                "{directory:?} isn't a full path: start it with / or ~/"
            )));
        }
    }
    Ok(trimmed)
}

fn is_full_path(path: &str) -> bool {
    path == "~" || path.starts_with("~/") || path.starts_with('/')
}

/// `path` with a leading `~` as the home directory.
pub(crate) fn expanded(path: &str) -> PathBuf {
    let home = std::env::var("HOME").ok();
    match (path.strip_prefix('~'), home) {
        (Some(""), Some(home)) => PathBuf::from(home),
        (Some(rest), Some(home)) if rest.starts_with('/') => {
            PathBuf::from(home).join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// Its settings, the defaults until saved.
pub(crate) async fn settings_get(
    deployment: &Deployment,
) -> Result<QuickAgentSettings, AgentError> {
    let mut tx = deployment.begin().await?;
    let stored = device_settings::get_stored(&mut tx, SETTINGS_KEY).await?;
    tx.commit().await?;
    Ok(match stored {
        Some(value) => serde_json::from_value(value)?,
        None => QuickAgentSettings::default(),
    })
}

/// The terminal it was last started in, if it ever was.
pub(crate) async fn terminal_get(
    deployment: &Deployment,
) -> Result<Option<QuickAgentTerminal>, AgentError> {
    let mut tx = deployment.begin().await?;
    let stored = device_settings::get_stored(&mut tx, TERMINAL_KEY).await?;
    tx.commit().await?;
    Ok(match stored {
        Some(value) if !value.is_null() => Some(serde_json::from_value(value)?),
        _ => None,
    })
}

async fn terminal_set(
    deployment: &Deployment,
    terminal: &QuickAgentTerminal,
) -> Result<(), AgentError> {
    let mut tx = deployment.begin().await?;
    device_settings::set(&mut tx, TERMINAL_KEY, terminal)
        .await
        .map_err(|error| AgentError::Invalid(error.to_string()))?;
    tx.commit().await?;
    Ok(())
}

/// The Quick Agent as a project agent's code takes it: an agent with no
/// project, never written to `app_agents`.
pub(crate) fn agent_of(terminal: &QuickAgentTerminal) -> Agent {
    Agent {
        id: Uuid::nil(),
        project_id: Uuid::nil(),
        user_id: Uuid::nil(),
        name: NAME.to_string(),
        agent: terminal.program,
        terminal: terminal.terminal,
        terminal_session_id: terminal.terminal_session_id.clone(),
        terminal_block_id: terminal.terminal_block_id.clone(),
        agent_session_id: terminal.agent_session_id.clone(),
        port: 0,
        inserted_at: terminal.started_at,
        updated_at: terminal.started_at,
        version: 1,
        deleted_at: None,
    }
}

async fn status_of(terminal: &QuickAgentTerminal, settings: &AgentSettings) -> AgentLiveStatus {
    let agent = agent_of(terminal);
    agents_statuses::list_for(std::slice::from_ref(&agent), settings)
        .await
        .pop()
        .unwrap_or(AgentLiveStatus {
            agent_id: agent.id,
            status: AgentStatus::Unknown,
            status_updated_at: None,
            agent_session_id: None,
            last_message: None,
        })
}

/// The terminal it runs in now: the one kept, else a new one when it
/// never started or its terminal is gone, resuming the session it had
/// when the command is the same.
pub(crate) async fn running(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
    agent_settings: &AgentSettings,
) -> Result<QuickAgentTerminal, AgentError> {
    let _started_alone = starts.lock.lock().await;
    let settings = settings_get(deployment).await?;
    let Some(kept) = terminal_get(deployment).await? else {
        return start(deployment, &settings, agent_settings, None).await;
    };
    let status = status_of(&kept, agent_settings).await;
    if status.status != AgentStatus::Stopped {
        return Ok(kept);
    }
    let resumed = (kept.command == settings.command && kept.command != QuickAgentCommand::Custom)
        .then(|| agents_statuses::transcript_session_id(&agent_of(&kept), &status))
        .flatten();
    start(deployment, &settings, agent_settings, resumed.as_deref()).await
}

/// Restart: ends its terminal and starts a new one, with the settings
/// saved and a new session.
pub(crate) async fn restarted(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
    agent_settings: &AgentSettings,
) -> Result<QuickAgentTerminal, AgentError> {
    let _started_alone = starts.lock.lock().await;
    let settings = settings_get(deployment).await?;
    if let Some(kept) = terminal_get(deployment).await? {
        agents::stop_terminal(agent_settings, &agent_of(&kept)).await;
    }
    start(deployment, &settings, agent_settings, None).await
}

/// Keeps the session id its status reports, when the kept one differs:
/// Codex's once found, Claude Code's after a `/clear`.
pub(crate) async fn keep_session_id(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
    terminal: &QuickAgentTerminal,
    status: &AgentLiveStatus,
) -> Result<(), AgentError> {
    let Some(reported) = &status.agent_session_id else {
        return Ok(());
    };
    if terminal.agent_session_id.as_ref() == Some(reported) {
        return Ok(());
    }
    let _alone = starts.lock.lock().await;
    let Some(kept) = terminal_get(deployment).await? else {
        return Ok(());
    };
    if kept.terminal_session_id != terminal.terminal_session_id {
        return Ok(());
    }
    terminal_set(
        deployment,
        &QuickAgentTerminal {
            agent_session_id: Some(reported.clone()),
            ..kept
        },
    )
    .await
}

/// Starts its terminal with the settings' command, resuming the session
/// given, and keeps the terminal's ids.
async fn start(
    deployment: &Deployment,
    settings: &QuickAgentSettings,
    agent_settings: &AgentSettings,
    resumed_session_id: Option<&str>,
) -> Result<QuickAgentTerminal, AgentError> {
    let program = program_of(settings);
    let agent_session_id = match (settings.command, resumed_session_id) {
        (_, Some(id)) => Some(id.to_string()),
        (QuickAgentCommand::Claude, None) => Some(Uuid::now_v7().to_string()),
        _ => None,
    };
    let files_directory = expanded(&settings.files_directory);
    let working_directory = expanded(&settings.working_directory);
    for directory in [&files_directory, &working_directory] {
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|error| {
                AgentError::Terminal(format!("could not create {}: {error}", directory.display()))
            })?;
    }
    let command = command_of(
        settings,
        agent_settings,
        agent_session_id.as_deref(),
        resumed_session_id.is_some(),
    );
    let instructions_value = match settings.command {
        QuickAgentCommand::Custom => None,
        _ => Some(agents::instructions_value(
            program,
            &instructions(&files_directory),
        )),
    };
    let started = start_terminal(
        agent_settings,
        &working_directory,
        &files_directory,
        instructions_value.as_deref(),
        &command,
    )
    .await
    .map_err(|error| AgentError::Terminal(error.to_string()))?;
    let terminal = QuickAgentTerminal {
        command: settings.command,
        program,
        terminal: if started.block_id.is_some() {
            AgentTerminal::Rex
        } else {
            AgentTerminal::Tmux
        },
        terminal_session_id: started.session_id,
        terminal_block_id: started.block_id,
        agent_session_id,
        started_at: Utc::now(),
    };
    if let Err(error) = terminal_set(deployment, &terminal).await {
        agents::stop_terminal(agent_settings, &agent_of(&terminal)).await;
        return Err(error);
    }
    tracing::info!(
        session = %terminal.terminal_session_id,
        resumed = resumed_session_id.is_some(),
        "started the Quick Agent"
    );
    Ok(terminal)
}

/// The agent the settings' command runs: a custom command is Codex when
/// its program is named `codex`, else Claude Code.
fn program_of(settings: &QuickAgentSettings) -> AgentProgram {
    match settings.command {
        QuickAgentCommand::Claude => AgentProgram::Claude,
        QuickAgentCommand::Codex => AgentProgram::Codex,
        QuickAgentCommand::Custom => {
            let program = settings
                .custom_command
                .split_whitespace()
                .next()
                .unwrap_or_default();
            let name = Path::new(program)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if name == AgentProgram::Codex.as_str() {
                AgentProgram::Codex
            } else {
                AgentProgram::Claude
            }
        }
    }
}

/// What it is told: what it is for, and where its files go.
fn instructions(files_directory: &Path) -> String {
    let directory = files_directory.display();
    format!(
        "You are the Quick Agent of Arc, for quick questions asked from a small window on the Mac. \
         Keep answers short. \
         Your files directory is {directory} (also in ${FILES_DIRECTORY_VARIABLE}). \
         Files the person pastes are saved there, and named in the prompt by their path. \
         Save in it what you make for the person. Create it when it is missing."
    )
}

/// What is typed into the terminal: the command with its session id
/// and the options reading its instructions, or the command resuming
/// the session. A custom command is typed as it is.
fn command_of(
    settings: &QuickAgentSettings,
    agent_settings: &AgentSettings,
    agent_session_id: Option<&str>,
    resumed: bool,
) -> String {
    let options = agents::instructions_options;
    match (settings.command, agent_session_id, resumed) {
        (QuickAgentCommand::Custom, _, _) => settings.custom_command.clone(),
        (QuickAgentCommand::Claude, Some(id), true) => format!(
            "{} --resume {id}{}",
            agent_settings.claude_command,
            options(AgentProgram::Claude)
        ),
        (QuickAgentCommand::Claude, Some(id), false) => format!(
            "{} --session-id {id}{}",
            agent_settings.claude_command,
            options(AgentProgram::Claude)
        ),
        (QuickAgentCommand::Claude, None, _) => format!(
            "{}{}",
            agent_settings.claude_command,
            options(AgentProgram::Claude)
        ),
        (QuickAgentCommand::Codex, Some(id), true) => format!(
            "{}{} resume {id}",
            agent_settings.codex_command,
            options(AgentProgram::Codex)
        ),
        (QuickAgentCommand::Codex, _, _) => format!(
            "{}{}",
            agent_settings.codex_command,
            options(AgentProgram::Codex)
        ),
    }
}

/// Starts a terminal in the working directory with the files
/// directory's variable and the instructions' variable, when there are
/// instructions, and types the command in: a Rex session labelled
/// `Arc` when Rex is installed, else a tmux session. A terminal left half
/// started is ended.
async fn start_terminal(
    settings: &AgentSettings,
    working_directory: &Path,
    files_directory: &Path,
    instructions: Option<&str>,
    command: &str,
) -> Result<StartedTerminal, StartError> {
    let files = files_directory.display().to_string();
    let mut environment = vec![(FILES_DIRECTORY_VARIABLE, files.as_str())];
    if let Some(instructions) = instructions {
        environment.push((agents::AGENT_INSTRUCTIONS_VARIABLE, instructions));
    }
    let directory = working_directory.display().to_string();
    if let Some(rex) = &settings.rex {
        let created = rex
            .create_session(
                REX_SESSION_LABEL,
                REX_WINDOW_LABEL,
                &directory,
                &environment,
            )
            .await?;
        if let Err(error) = rex.send_command(&created.block_id, command).await {
            let _ = rex.kill_session(&created.session_id).await;
            return Err(error.into());
        }
        return Ok(StartedTerminal {
            session_id: created.session_id,
            block_id: Some(created.block_id),
        });
    }
    let tmux = &settings.tmux;
    let name = agents::free_session_name(tmux, TMUX_SESSION_NAME).await?;
    tmux.create_session(&name, &settings.shell, &directory, &environment)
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

/// Starts the Quick Agent again whenever its terminal is gone, once it
/// has started: the first start is the window's, so a server that never
/// showed it, such as a test's, starts nothing.
#[derive(Debug)]
pub struct QuickAgentKeeper;

#[async_trait]
impl ServerTask for QuickAgentKeeper {
    fn name(&self) -> &'static str {
        "quick_agent_keeper"
    }

    async fn run(
        &self,
        deployment: &Deployment,
        state: &Arc<ServerState>,
    ) -> Result<(), TaskFailure> {
        if deployment.role != Role::Server {
            return Ok(());
        }
        loop {
            if let Err(error) = keep_running(deployment, &state.quick_agent_starts).await {
                tracing::warn!(%error, "the Quick Agent could not be started");
            }
            tokio::time::sleep(KEEP_RUNNING_EVERY).await;
        }
    }
}

/// Starts it again when it has started before and its terminal is gone.
async fn keep_running(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
) -> Result<(), AgentError> {
    if terminal_get(deployment).await?.is_none() {
        return Ok(());
    }
    running(deployment, starts, &agent_settings().await).await?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::agents::tests::test_settings;
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    /// Settings that start in the folder and keep files in it.
    pub(crate) fn settings_in(folder: &Path, command: QuickAgentCommand) -> QuickAgentSettings {
        QuickAgentSettings {
            command,
            custom_command: String::new(),
            working_directory: folder.display().to_string(),
            files_directory: folder.join("files").display().to_string(),
        }
    }

    pub(crate) async fn settings_saved(deployment: &Deployment, settings: &QuickAgentSettings) {
        let mut tx = deployment.begin().await.expect("a transaction");
        device_settings::set(&mut tx, SETTINGS_KEY, settings)
            .await
            .expect("saved");
        tx.commit().await.expect("committed");
    }

    #[test]
    fn quick_agent_checked_settings() {
        let custom = QuickAgentSettings {
            command: QuickAgentCommand::Custom,
            custom_command: "  ".to_string(),
            ..QuickAgentSettings::default()
        };
        assert!(matches!(checked(&custom), Err(AgentError::Invalid(_))));
        let relative = QuickAgentSettings {
            files_directory: "files".to_string(),
            ..QuickAgentSettings::default()
        };
        assert!(matches!(checked(&relative), Err(AgentError::Invalid(_))));
        let spaced = QuickAgentSettings {
            working_directory: " ~/code ".to_string(),
            ..QuickAgentSettings::default()
        };
        assert_eq!(
            checked(&spaced).expect("checked").working_directory,
            "~/code"
        );
    }

    #[test]
    fn quick_agent_program_of_a_custom_command() {
        let custom = |command: &str| QuickAgentSettings {
            command: QuickAgentCommand::Custom,
            custom_command: command.to_string(),
            ..QuickAgentSettings::default()
        };
        assert_eq!(
            program_of(&custom("/opt/bin/codex --full-auto")),
            AgentProgram::Codex
        );
        assert_eq!(
            program_of(&custom("claude --model haiku")),
            AgentProgram::Claude
        );
    }

    #[test]
    fn quick_agent_command_of() {
        let server = TestServer::start("quick-agent-commands");
        let agent_settings = AgentSettings {
            claude_command: "claude".to_string(),
            codex_command: "codex".to_string(),
            ..test_settings(&server)
        };
        let claude = QuickAgentSettings::default();
        let started = command_of(&claude, &agent_settings, Some("abc"), false);
        assert_eq!(
            started,
            "claude --session-id abc --append-system-prompt \"$ARC_AGENT_INSTRUCTIONS\""
        );
        let resumed = command_of(&claude, &agent_settings, Some("abc"), true);
        assert!(resumed.starts_with("claude --resume abc "), "{resumed}");
        let codex = QuickAgentSettings {
            command: QuickAgentCommand::Codex,
            ..QuickAgentSettings::default()
        };
        let resumed = command_of(&codex, &agent_settings, Some("xyz"), true);
        assert!(
            resumed.starts_with("codex -c ") && resumed.ends_with(" resume xyz"),
            "{resumed}"
        );
        let custom = QuickAgentSettings {
            command: QuickAgentCommand::Custom,
            custom_command: "aider --yes".to_string(),
            ..QuickAgentSettings::default()
        };
        assert_eq!(
            command_of(&custom, &agent_settings, None, true),
            "aider --yes"
        );
    }

    #[tokio::test]
    async fn quick_agent_starts_once_resumes_when_gone_and_restarts_anew() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("quick-agent");
            let deployment = Deployment::new(database, Role::Server);
            let agent_settings = test_settings(&terminals);
            let starts = QuickAgentStarts::default();
            settings_saved(
                &deployment,
                &settings_in(folder.path(), QuickAgentCommand::Claude),
            )
            .await;
            keep_running(&deployment, &starts)
                .await
                .expect("nothing to keep");
            assert_eq!(terminal_get(&deployment).await.expect("read"), None);

            let first = running(&deployment, &starts, &agent_settings)
                .await
                .expect("started");
            assert_eq!(first.terminal, AgentTerminal::Tmux);
            assert!(first.terminal_session_id.starts_with(TMUX_SESSION_NAME));
            assert!(folder.path().join("files").is_dir());
            let session_id = first.agent_session_id.clone().expect("a session id");
            let screen = terminals
                .tmux
                .capture_pane_showing(&first.terminal_session_id, &session_id)
                .await;
            assert!(
                screen.contains(&format!("claude --session-id {session_id}")),
                "screen was: {screen}"
            );
            let again = running(&deployment, &starts, &agent_settings)
                .await
                .expect("still running");
            assert_eq!(again, first);

            terminals
                .tmux
                .kill_session(&first.terminal_session_id)
                .await
                .expect("killed, as by a restart");
            let resumed = running(&deployment, &starts, &agent_settings)
                .await
                .expect("resumed");
            assert_eq!(resumed.agent_session_id, first.agent_session_id);
            let screen = terminals
                .tmux
                .capture_pane_showing(&resumed.terminal_session_id, "--resume")
                .await;
            assert!(
                screen.contains(&format!("claude --resume {session_id}")),
                "screen was: {screen}"
            );

            let restarted = restarted(&deployment, &starts, &agent_settings)
                .await
                .expect("restarted");
            assert_ne!(restarted.agent_session_id, first.agent_session_id);
            let sessions = terminals.tmux.list_sessions().await.expect("listed");
            assert_eq!(sessions.len(), 1, "{sessions:?}");
            assert_eq!(
                terminal_get(&deployment).await.expect("read"),
                Some(restarted)
            );
        })
        .await;
    }
}
