//! Show in terminal: brings the agent's terminal to the front on the
//! server's machine. A tmux session is shown in the terminal app, in a
//! window already attached to it or a new one; a Rex session in the Rex
//! app. From Code Reviewer's `show_session_in_terminal_app`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings};
use crate::data::app_agents::{Agent, AgentTerminal};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::terminal_app::{self, ShowOutcome};

/// What Show in terminal did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalWindow {
    pub outcome: ShowOutcome,
}

/// Brings the agent's terminal to the front, opening a window when none
/// shows it, on the server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
) -> Result<TerminalWindow, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    create_for(&agent, AgentSettings::detected().await).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    agent_id: Uuid,
) -> Result<TerminalWindow, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let path = format!("/api/agents/{agent_id}/terminal_window");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, None)
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// Brings `agent`'s terminal to the front, with the terminal settings
/// given. The Quick Agent's window uses it too.
pub(crate) async fn create_for(
    agent: &Agent,
    settings: &AgentSettings,
) -> Result<TerminalWindow, AgentError> {
    let terminal_error = |error: String| AgentError::Terminal(error);
    let outcome = match agent.terminal {
        AgentTerminal::Tmux => {
            let tmux = &settings.tmux;
            let name = &agent.terminal_session_id;
            if !tmux
                .has_session(name)
                .await
                .map_err(|error| terminal_error(error.to_string()))?
            {
                return Err(AgentError::TerminalGone);
            }
            tmux.show_session_in_window_title(name)
                .await
                .map_err(|error| terminal_error(error.to_string()))?;
            let client_ttys = tmux
                .list_client_ttys(name)
                .await
                .map_err(|error| terminal_error(error.to_string()))?;
            terminal_app::show_tmux_session(
                settings.terminal_app,
                tmux.program(),
                name,
                &client_ttys,
            )
            .await
            .map_err(|error| terminal_error(error.to_string()))?
        }
        AgentTerminal::Rex => {
            let rex = settings
                .rex
                .as_ref()
                .ok_or_else(|| terminal_error("Rex isn't installed on the server".to_string()))?;
            match rex.show_session(&agent.terminal_session_id).await {
                Ok(0) => {
                    return Err(terminal_error(
                        "no Rex app is open to show the session in".to_string(),
                    ));
                }
                Ok(_) => ShowOutcome::Focused,
                Err(error) => return Err(terminal_error(error.to_string())),
            }
        }
    };
    Ok(TerminalWindow { outcome })
}
