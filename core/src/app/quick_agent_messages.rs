//! The Quick Agent's messages, as its window shows them: its status and
//! its transcript, read as a project agent's are, see `agents_messages`.
//! Asking for them starts it when it never started or its terminal is
//! gone, see `quick_agent::running`. A device asks the server.

use crate::app::agents::{AgentError, AgentSettings};
use crate::app::agents_messages::{self, AgentMessages};
use crate::app::quick_agent::{self, QuickAgentStarts};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Its status and messages, on the server, started first when it isn't
/// running.
pub async fn list(
    deployment: &Deployment,
    _user: &User,
    starts: &QuickAgentStarts,
) -> Result<AgentMessages, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    list_with(deployment, starts, &quick_agent::agent_settings().await).await
}

/// `list`, asked of the server by the user signed in on this device.
pub async fn list_on_device(deployment: &Deployment) -> Result<AgentMessages, AgentError> {
    crate::app::agents::asks_the_server(deployment).await?;
    Ok(crate::sync::online_reads::get(deployment, "/api/quick_agent/messages").await?)
}

/// `list`, with the terminal settings given.
pub(crate) async fn list_with(
    deployment: &Deployment,
    starts: &QuickAgentStarts,
    agent_settings: &AgentSettings,
) -> Result<AgentMessages, AgentError> {
    let terminal = quick_agent::running(deployment, starts, agent_settings).await?;
    let listed =
        agents_messages::list_for(&quick_agent::agent_of(&terminal), agent_settings).await?;
    quick_agent::keep_session_id(deployment, starts, &terminal, &listed.status).await?;
    Ok(listed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::test_settings;
    use crate::app::agents_statuses::AgentStatus;
    use crate::app::quick_agent::QuickAgentCommand;
    use crate::app::quick_agent::tests::{settings_in, settings_saved};
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    const TRANSCRIPT: &str = r#"{"type":"user","uuid":"u1","timestamp":"2026-11-04T19:50:08.854Z","origin":{"kind":"human"},"message":{"role":"user","content":"What time is it in Tokyo?"}}
{"type":"assistant","uuid":"a1","message":{"id":"msg_1","role":"assistant","content":[{"type":"text","text":"Nine in the morning."}]}}
"#;

    #[tokio::test]
    async fn quick_agent_messages_start_it_and_read_its_transcript() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let claude = tempfile::tempdir().expect("Claude's folder");
            let terminals = TestServer::start("quick-agent-messages");
            let deployment = Deployment::new(database, Role::Server);
            let starts = QuickAgentStarts::default();
            let agent_settings = AgentSettings {
                claude_directory: Some(claude.path().to_path_buf()),
                ..test_settings(&terminals)
            };
            settings_saved(
                &deployment,
                &settings_in(folder.path(), QuickAgentCommand::Claude),
            )
            .await;

            let first = list_with(&deployment, &starts, &agent_settings)
                .await
                .expect("listed");
            assert_eq!(first.transcript, None);
            assert_eq!(first.status.status, AgentStatus::NoAgent);

            let terminal = quick_agent::running(&deployment, &starts, &agent_settings)
                .await
                .expect("running");
            let session_id = terminal.agent_session_id.clone().expect("a session id");
            let project_folder = claude.path().join("projects").join("-home");
            std::fs::create_dir_all(&project_folder).expect("a folder");
            std::fs::write(
                project_folder.join(format!("{session_id}.jsonl")),
                TRANSCRIPT,
            )
            .expect("written");

            let listed = list_with(&deployment, &starts, &agent_settings)
                .await
                .expect("listed");
            let transcript = listed.transcript.expect("a transcript");
            assert_eq!(transcript.messages.len(), 2);
        })
        .await;
    }
}
