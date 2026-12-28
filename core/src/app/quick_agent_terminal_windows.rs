//! Show terminal, in the Quick Agent's window: brings its terminal to
//! the front on the server's machine, as for a project agent, see
//! `agents_terminal_windows`. For when it waits for an answer there, as
//! Claude Code's trust question for a new folder. A device asks the
//! server.

use crate::app::agents::AgentError;
use crate::app::agents_terminal_windows::{self, TerminalWindow};
use crate::app::quick_agent;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Brings its terminal to the front, on the server.
pub async fn create(deployment: &Deployment, _user: &User) -> Result<TerminalWindow, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let terminal = quick_agent::terminal_get(deployment)
        .await?
        .ok_or(AgentError::TerminalGone)?;
    let agent_settings = quick_agent::agent_settings().await;
    agents_terminal_windows::create_for(&quick_agent::agent_of(&terminal), &agent_settings).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
) -> Result<TerminalWindow, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let answer = server
        .json(
            reqwest::Method::POST,
            &token,
            "/api/quick_agent/terminal_window",
            None,
        )
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}
