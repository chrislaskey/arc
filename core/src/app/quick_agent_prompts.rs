//! Prompts sent to the Quick Agent: typed into its terminal as a project
//! agent's are, see `agents_prompts`. Clear is the prompt `/clear`. A
//! device asks the server.

use crate::app::agents::{AgentError, AgentSettings};
use crate::app::agents_prompts::{self, PromptNew};
use crate::app::quick_agent::{self, QuickAgentStarts};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Types the prompt into its terminal and presses Enter, on the server.
pub async fn create(
    deployment: &Deployment,
    _user: &User,
    starts: &QuickAgentStarts,
    new: &PromptNew,
) -> Result<(), AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    create_with(
        deployment,
        starts,
        &quick_agent::agent_settings().await,
        new,
    )
    .await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    new: &PromptNew,
) -> Result<(), AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    server
        .json(
            reqwest::Method::POST,
            &token,
            "/api/quick_agent/prompts",
            Some(&body),
        )
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(())
}

/// `create`, with the terminal settings given.
pub(crate) async fn create_with(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
    agent_settings: &AgentSettings,
    new: &PromptNew,
) -> Result<(), AgentError> {
    let terminal = quick_agent::running(deployment, starts, agent_settings).await?;
    agents_prompts::create_for(&quick_agent::agent_of(&terminal), agent_settings, new).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents_prompts::tests::settings_with_cat_as_claude;
    use crate::app::quick_agent::QuickAgentCommand;
    use crate::app::quick_agent::tests::{settings_in, settings_saved};
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    #[tokio::test]
    async fn quick_agent_prompts_create_types_into_its_pane() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let programs = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("quick-agent-prompts");
            let deployment = Deployment::new(database, Role::Server);
            let starts = QuickAgentStarts::default();
            let agent_settings = settings_with_cat_as_claude(&terminals, programs.path());
            settings_saved(
                &deployment,
                &settings_in(folder.path(), QuickAgentCommand::Claude),
            )
            .await;

            let clear = PromptNew {
                prompt: "/clear".to_string(),
            };
            let mut sent = Err(AgentError::NotRunning);
            for _ in 0..50 {
                sent = create_with(&deployment, &starts, &agent_settings, &clear).await;
                if !matches!(sent, Err(AgentError::NotRunning)) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            sent.expect("sent");
            let terminal = quick_agent::running(&deployment, &starts, &agent_settings)
                .await
                .expect("running");
            let screen = terminals
                .tmux
                .capture_pane_showing(&terminal.terminal_session_id, "/clear\n/clear")
                .await;
            assert!(screen.contains("/clear"), "screen was: {screen}");
        })
        .await;
    }
}
