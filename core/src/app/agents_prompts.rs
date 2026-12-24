//! Prompts sent to an agent: typed into its terminal on the server's
//! machine, never stored, as the agent writes them to its transcript.
//! In tmux the prompt is pasted into the agent's pane; in Rex into its
//! block, once its process is still the agent. A device asks the server,
//! through its HTTP client, since a prompt is no row of a table.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings};
use crate::app::agents_statuses;
use crate::data::app_agents::{Agent, AgentTerminal};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// What the prompt form sends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptNew {
    pub prompt: String,
}

/// Types the prompt into the agent's terminal and presses Enter, on the
/// server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
    new: &PromptNew,
) -> Result<(), AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    let settings = AgentSettings::for_project(deployment, user, agent.project_id).await?;
    create_for(&agent, &settings, new).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    agent_id: Uuid,
    new: &PromptNew,
) -> Result<(), AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    let path = format!("/api/agents/{agent_id}/prompts");
    server
        .json(reqwest::Method::POST, &token, &path, Some(&body))
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(())
}

/// Types the prompt into the agent's terminal, with the settings given.
pub(crate) async fn create_for(
    agent: &Agent,
    settings: &AgentSettings,
    new: &PromptNew,
) -> Result<(), AgentError> {
    let prompt = new.prompt.trim();
    if prompt.is_empty() {
        return Err(AgentError::PromptEmpty);
    }
    let process = agents_statuses::agent_process(agent, settings).await?;
    let terminal_error = |error: String| AgentError::Terminal(error);
    match (agent.terminal, &process.tmux_pane_id, &settings.rex) {
        (AgentTerminal::Tmux, Some(pane_id), _) => settings
            .tmux
            .send_prompt_to_pane(pane_id, prompt)
            .await
            .map_err(|error| terminal_error(error.to_string())),
        (AgentTerminal::Rex, _, Some(rex)) => {
            let block_id = agent.terminal_block_id.as_deref().unwrap_or_default();
            rex.send_prompt(block_id, prompt, process.pid)
                .await
                .map_err(|error| terminal_error(error.to_string()))
        }
        _ => Err(AgentError::NotRunning),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use super::*;
    use crate::app::agents::tests::{new_agent, project_in, test_settings};
    use crate::app::posts::tests::user;
    use crate::data::app_agents::AgentProgram;
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    /// Settings whose `claude` is `cat` under that name, which `ps`
    /// shows as `claude`, so the agent runs and echoes what it is sent.
    /// The `#` keeps Arc's `--session-id` from it.
    pub(crate) fn settings_with_cat_as_claude(server: &TestServer, folder: &Path) -> AgentSettings {
        let claude = folder.join("claude");
        std::os::unix::fs::symlink("/bin/cat", &claude).expect("linked");
        AgentSettings {
            claude_command: format!("{} #", claude.display()),
            ..test_settings(server)
        }
    }

    #[tokio::test]
    async fn agents_prompts_create_types_into_the_agents_pane() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let programs = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-prompts");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = settings_with_cat_as_claude(&terminals, programs.path());
            let agent = agents::create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(settings.clone()),
            )
            .await
            .expect("an agent");

            let mut sent = Err(AgentError::NotRunning);
            for _ in 0..50 {
                let new = PromptNew {
                    prompt: "Fix the toolbar".to_string(),
                };
                sent = create_for(&agent, &settings, &new).await;
                if !matches!(sent, Err(AgentError::NotRunning)) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            sent.expect("sent");
            let screen = terminals
                .tmux
                .capture_pane_showing(&agent.terminal_session_id, "Fix the toolbar")
                .await;
            assert!(screen.contains("Fix the toolbar"), "screen was: {screen}");

            let blank = PromptNew {
                prompt: "  ".to_string(),
            };
            let refused = create_for(&agent, &settings, &blank).await;
            assert!(matches!(refused, Err(AgentError::PromptEmpty)));
            terminals
                .tmux
                .kill_session(&agent.terminal_session_id)
                .await
                .expect("killed");
            let new = PromptNew {
                prompt: "Again".to_string(),
            };
            let gone = create_for(&agent, &settings, &new).await;
            assert!(matches!(gone, Err(AgentError::TerminalGone)), "{gone:?}");
        })
        .await;
    }
}
