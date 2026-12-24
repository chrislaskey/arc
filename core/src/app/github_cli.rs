//! Whether the GitHub CLI, `gh`, is installed on the server's machine.
//! It is optional: a project from a pull request's link needs it, see
//! `app::pull_requests`, so New project offers that only once it is
//! installed. A device asks the server.

use serde::{Deserialize, Serialize};

use crate::app::pull_requests::PullRequestError;
use crate::app::users::UserError;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::github_cli::GithubCli;
use crate::sync;
use crate::sync::online_reads::{self, OnlineReadError};

/// What the server's machine has of `gh`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubCliStatus {
    pub installed: bool,
}

/// Whether `gh` runs on the server's machine, for a signed-in user.
pub async fn get(
    deployment: &Deployment,
    _user: &User,
) -> Result<GithubCliStatus, PullRequestError> {
    if deployment.role == Role::Device {
        if sync::status(deployment)
            .await
            .map_err(OnlineReadError::from)?
            .local
        {
            return Err(UserError::LocalUser.into());
        }
        return Ok(online_reads::get(deployment, "/api/github_cli").await?);
    }
    Ok(get_with(&GithubCli::detected().await).await)
}

/// `get`, with the `gh` given.
pub(crate) async fn get_with(github: &GithubCli) -> GithubCliStatus {
    GithubCliStatus {
        installed: github.installed().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn github_cli_get_a_missing_program() {
        let status = get_with(&GithubCli::new("/no/such/gh-arc")).await;
        assert!(!status.installed);
        let status = get_with(&GithubCli::new("/bin/echo")).await;
        assert!(status.installed, "a program that answers --version");
    }
}
