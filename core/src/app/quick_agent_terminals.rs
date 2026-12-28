//! Restart, on the Quick Agent's settings page: ends its terminal and
//! starts a new one with the settings saved, as a new session, see
//! `quick_agent::restarted`. A device asks the server.

use crate::app::agents::AgentError;
use crate::app::quick_agent::{self, QuickAgent, QuickAgentStarts};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Starts it again in a new terminal, on the server, and answers it as
/// the settings page shows it.
pub async fn create(
    deployment: &Deployment,
    _user: &User,
    starts: &QuickAgentStarts,
) -> Result<QuickAgent, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent_settings = quick_agent::agent_settings().await;
    quick_agent::restarted(deployment, starts, &agent_settings).await?;
    quick_agent::get_with(deployment, &agent_settings).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
) -> Result<QuickAgent, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let answer = server
        .json(
            reqwest::Method::POST,
            &token,
            "/api/quick_agent/terminal",
            None,
        )
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}
