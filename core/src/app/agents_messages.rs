//! An agent's messages: what its transcript holds, the prompts sent and
//! the agent's answers, read on the server's machine and never stored,
//! see `docs/suggestions/arc-agents.md`. The transcript is found by the
//! session id the agent's status reports, else the one its row keeps:
//! Claude Code's in `~/.claude/projects`, Codex's rollout in
//! `~/.codex/sessions`. A device asks the server.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings};
use crate::app::agents_statuses::{self, AgentLiveStatus};
use crate::data::app_agents::{Agent, AgentProgram};
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::claude_code;
use crate::services::agents::messages::{Transcript, TranscriptError};
use crate::services::agents::{claude_code_transcript, codex_transcript};
use crate::sync::online_reads;

/// What an agent's page shows of it, live: its status and its messages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentMessages {
    pub status: AgentLiveStatus,
    /// None until the agent writes its transcript, as before the first
    /// prompt, or while Codex's session id is not found yet.
    pub transcript: Option<Transcript>,
}

/// The agent's status and messages.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
) -> Result<AgentMessages, AgentError> {
    if agents::asks_the_server(deployment).await? {
        let path = format!("/api/agents/{agent_id}/messages");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    let settings = AgentSettings::for_project(deployment, user, agent.project_id).await?;
    let listed = list_for(&agent, &settings).await?;
    agents_statuses::keep_session_ids(
        deployment,
        std::slice::from_ref(&agent),
        std::slice::from_ref(&listed.status),
    )
    .await?;
    Ok(listed)
}

/// The agent's status and messages, with the settings given.
pub(crate) async fn list_for(
    agent: &Agent,
    settings: &AgentSettings,
) -> Result<AgentMessages, AgentError> {
    let status = agents_statuses::list_for(std::slice::from_ref(agent), settings)
        .await
        .pop()
        .ok_or(AgentError::NotFound { id: agent.id })?;
    let transcript = transcript_of(agent, &status, settings).await?;
    Ok(AgentMessages { status, transcript })
}

/// The agent's transcript, read in a blocking task: none when it has no
/// session id or no transcript yet.
async fn transcript_of(
    agent: &Agent,
    status: &AgentLiveStatus,
    settings: &AgentSettings,
) -> Result<Option<Transcript>, AgentError> {
    let Some(session_id) = agents_statuses::transcript_session_id(agent, status) else {
        return Ok(None);
    };
    let read = match (
        agent.agent,
        &settings.claude_directory,
        &settings.codex_sessions_directory,
    ) {
        (AgentProgram::Claude, Some(directory), _) => {
            let projects = claude_code::projects_directory(directory);
            tokio::task::spawn_blocking(move || {
                claude_code_transcript::read_transcript(&projects, &session_id)
            })
            .await
        }
        (AgentProgram::Codex, _, Some(sessions)) => {
            let sessions = sessions.clone();
            tokio::task::spawn_blocking(move || {
                codex_transcript::read_transcript(&sessions, &session_id)
            })
            .await
        }
        _ => return Ok(None),
    }
    .map_err(|error| AgentError::Transcript(error.to_string()))?;
    match read {
        Ok(transcript) => Ok(Some(transcript)),
        Err(TranscriptError::NotFound(_)) => Ok(None),
        Err(error) => Err(AgentError::Transcript(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::{new_agent, project_in, test_settings};
    use crate::app::agents_statuses::AgentStatus;
    use crate::app::posts::tests::user;
    use crate::database::with_each_database;
    use crate::deployment::Role;
    use crate::services::agents::messages::MessageRole;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    const TRANSCRIPT: &str = r#"{"type":"user","uuid":"u1","timestamp":"2026-11-04T19:50:08.854Z","origin":{"kind":"human"},"message":{"role":"user","content":"Fix the **bug**"}}
{"type":"assistant","uuid":"a1","message":{"id":"msg_1","role":"assistant","content":[{"type":"text","text":"Fixed it."}]}}
"#;

    #[tokio::test]
    async fn agents_messages_read_the_transcript_by_the_session_id() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let claude = tempfile::tempdir().expect("Claude's folder");
            let terminals = TestServer::start("agents-messages");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = AgentSettings {
                claude_directory: Some(claude.path().to_path_buf()),
                ..test_settings(&terminals)
            };
            let agent = agents::create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Claude),
                Some(settings.clone()),
            )
            .await
            .expect("an agent");

            let before = list_for(&agent, &settings).await.expect("read");
            assert_eq!(before.transcript, None, "nothing written yet");
            assert_eq!(before.status.status, AgentStatus::NoAgent);

            let session_id = agent.agent_session_id.clone().expect("a session id");
            let project_folder = claude.path().join("projects/-code-arc");
            std::fs::create_dir_all(&project_folder).expect("made");
            std::fs::write(
                project_folder.join(format!("{session_id}.jsonl")),
                TRANSCRIPT,
            )
            .expect("written");

            let after = list_for(&agent, &settings).await.expect("read");
            let transcript = after.transcript.expect("a transcript");
            let roles: Vec<_> = transcript
                .messages
                .iter()
                .map(|message| message.role)
                .collect();
            assert_eq!(roles, [MessageRole::User, MessageRole::Assistant]);
            assert_eq!(after.status.last_message.as_deref(), Some("Fixed it."));

            assert_eq!(
                agents::get(&deployment, &alice, agent.id)
                    .await
                    .expect("shown"),
                agent
            );
            let stranger = agents::get(&deployment, &bob, agent.id).await;
            assert!(matches!(stranger, Err(AgentError::NotFound { .. })));
        })
        .await;
    }

    const ROLLOUT: &str = r#"{"timestamp":"2026-11-14T14:30:12.001Z","type":"session_meta","payload":{"id":"5973b6c0-94b8-487b-a530-2aeb6098ae0e","cwd":"/repo"}}
{"timestamp":"2026-11-14T14:30:20.000Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Review the diff"}]}}
{"timestamp":"2026-11-14T14:30:40.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Looks right."}]}}
"#;

    #[tokio::test]
    async fn agents_messages_read_codex_by_the_kept_session_id() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let codex_sessions = tempfile::tempdir().expect("Codex's folder");
            let terminals = TestServer::start("agents-codex");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = AgentSettings {
                codex_sessions_directory: Some(codex_sessions.path().to_path_buf()),
                ..test_settings(&terminals)
            };
            let agent = agents::create_with(
                &deployment,
                &alice,
                project.id,
                &new_agent("", AgentProgram::Codex),
                Some(settings.clone()),
            )
            .await
            .expect("an agent");
            assert_eq!(agent.agent_session_id, None, "Codex picks its own");
            let session_id = "5973b6c0-94b8-487b-a530-2aeb6098ae0e";
            let day = codex_sessions.path().join("2026/11/14");
            std::fs::create_dir_all(&day).expect("made");
            std::fs::write(
                day.join(format!("rollout-2026-11-14T14-30-12-{session_id}.jsonl")),
                ROLLOUT,
            )
            .expect("written");

            let found = AgentLiveStatus {
                agent_session_id: Some(session_id.to_string()),
                ..list_for(&agent, &settings).await.expect("read").status
            };
            agents_statuses::keep_session_ids(
                &deployment,
                std::slice::from_ref(&agent),
                std::slice::from_ref(&found),
            )
            .await
            .expect("kept");
            let kept = agents::get(&deployment, &alice, agent.id)
                .await
                .expect("shown");
            assert_eq!(kept.agent_session_id.as_deref(), Some(session_id));
            assert_eq!(kept.version, agent.version + 1);

            let read = list_for(&kept, &settings).await.expect("read");
            let transcript = read.transcript.expect("the rollout");
            let roles: Vec<_> = transcript
                .messages
                .iter()
                .map(|message| message.role)
                .collect();
            assert_eq!(roles, [MessageRole::User, MessageRole::Assistant]);
            assert_eq!(read.status.last_message.as_deref(), Some("Looks right."));
        })
        .await;
    }
}
