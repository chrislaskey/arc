//! Continue: a new terminal for an agent whose terminal is gone, as after
//! a restart, on the server's machine. It starts in the project's
//! worktree with the agent's port, as the first did, and types the
//! command that resumes the agent's session: `claude --resume <id>` or
//! `codex resume <id>`. The row then keeps the new terminal's ids. A
//! device asks the server through its HTTP client, as for prompts.

use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings};
use crate::app::agents_statuses::{self, AgentStatus};
use crate::app::projects;
use crate::data::app_agents::{self, Agent};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Starts a new terminal for the stopped agent and resumes its session,
/// on the server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
) -> Result<Agent, AgentError> {
    create_with(deployment, user, agent_id, AgentSettings::detected().await).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    agent_id: Uuid,
) -> Result<Agent, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let path = format!("/api/agents/{agent_id}/terminal");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, None)
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// `create`, with the settings given.
pub(crate) async fn create_with(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
    settings: &AgentSettings,
) -> Result<Agent, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    let status = agents_statuses::list_for(std::slice::from_ref(&agent), settings)
        .await
        .pop()
        .ok_or(AgentError::NotFound { id: agent.id })?;
    if status.status != AgentStatus::Stopped {
        return Err(AgentError::TerminalRunning);
    }
    let project = projects::get(deployment, user, agent.project_id)
        .await
        .map_err(|_| AgentError::ProjectNotFound)?;
    if !std::path::Path::new(&project.worktree_path).is_dir() {
        return Err(AgentError::WorktreeMissing);
    }
    let session_id = agents_statuses::transcript_session_id(&agent, &status);
    let command = settings.resume_command(
        agent.agent,
        session_id.as_deref(),
        &project.artifacts_directory,
    );
    let started = agents::start_terminal(settings, &agent, &project, &command)
        .await
        .map_err(|error| AgentError::Terminal(error.to_string()))?;
    let restarted = Agent {
        terminal_session_id: started.session_id.clone(),
        terminal_block_id: started.block_id.clone(),
        ..agent.clone()
    };
    let written = async {
        let mut tx = deployment.begin().await?;
        let updated = app_agents::update_terminal(
            &mut tx,
            deployment.role,
            agent.id,
            &started.session_id,
            started.block_id.as_deref(),
        )
        .await?;
        tx.commit().await?;
        Ok::<_, AgentError>(updated)
    }
    .await;
    if written.is_err() {
        agents::stop_terminal(settings, &restarted).await;
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::{new_agent, project_in, test_settings};
    use crate::app::posts::tests::user;
    use crate::data::app_agents::AgentProgram;
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    #[test]
    fn agents_terminals_resume_command() {
        let server = TestServer::start("resume-unused");
        let settings = AgentSettings {
            claude_command: "claude".to_string(),
            codex_command: "codex".to_string(),
            ..test_settings(&server)
        };
        assert_eq!(
            settings.resume_command(AgentProgram::Claude, Some("abc"), ""),
            "claude --resume abc"
        );
        assert_eq!(
            settings.resume_command(AgentProgram::Codex, Some("abc"), ""),
            "codex resume abc"
        );
        assert_eq!(
            settings.resume_command(AgentProgram::Codex, None, ""),
            "codex"
        );
        let told = settings.resume_command(AgentProgram::Codex, Some("abc"), "/a b/artifacts");
        assert!(
            told.starts_with("codex -c 'developer_instructions=\"The artifacts directory")
                && told.ends_with(" resume abc"),
            "{told}"
        );
    }

    #[tokio::test]
    async fn agents_terminals_create_resumes_a_stopped_agent() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("agents-continue");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);
            let agent = agents::create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(settings.clone()),
            )
            .await
            .expect("an agent");

            let running = create_with(&deployment, &alice, agent.id, &settings).await;
            assert!(matches!(running, Err(AgentError::TerminalRunning)));

            terminals
                .tmux
                .kill_session(&agent.terminal_session_id)
                .await
                .expect("killed, as by a restart");
            let continued = create_with(&deployment, &alice, agent.id, &settings)
                .await
                .expect("continued");

            assert_eq!(continued.terminal_session_id, agent.terminal_session_id);
            assert_eq!(continued.port, agent.port);
            assert_eq!(continued.version, agent.version + 1);
            let session_id = agent.agent_session_id.clone().expect("a session id");
            let screen = terminals
                .tmux
                .capture_pane_showing(&continued.terminal_session_id, &session_id)
                .await;
            assert!(
                screen.contains(&format!("claude --resume {session_id}")),
                "screen was: {screen}"
            );
        })
        .await;
    }
}
