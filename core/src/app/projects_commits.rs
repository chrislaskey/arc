//! Commits of a project's worktree: every change staged and committed
//! with the message written on the Code page, by git on the server's
//! machine. Never stored, as git keeps them. A device asks the server,
//! through its HTTP client, since a commit is no row of a table.

use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::git_worktrees;

/// What the commit dialog sends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitNew {
    pub message: String,
}

/// The commit made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitCreated {
    /// Its short hash.
    pub commit: String,
}

/// Stages every change in the project's worktree and commits it, on the
/// server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &CommitNew,
) -> Result<CommitCreated, ProjectError> {
    if deployment.role == Role::Device {
        return Err(ProjectError::Rejected("online_only".to_string()));
    }
    let message = new.message.trim();
    if message.is_empty() {
        return Err(ProjectError::Invalid(
            "a commit needs a message".to_string(),
        ));
    }
    let project = projects::get_active(deployment, user, project_id).await?;
    let commit = git_worktrees::commit_all(Path::new(&project.worktree_path), message)
        .await
        .map_err(|error| ProjectError::Worktree(error.to_string()))?;
    Ok(CommitCreated { commit })
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    project_id: Uuid,
    new: &CommitNew,
) -> Result<CommitCreated, ProjectError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    let path = format!("/api/projects/{project_id}/commits");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, Some(&body))
        .await
        .map_err(|error| ProjectError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::project_in;
    use crate::app::posts::tests::user;
    use crate::database::with_each_database;

    #[tokio::test]
    async fn projects_commits_create_commits_the_worktree() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let alice = user(&server, "alice@example.com").await;
            let folder = tempfile::tempdir().expect("a folder");
            let project = project_in(&server, &alice, folder.path()).await;
            let blank = CommitNew {
                message: "  ".to_string(),
            };
            assert!(matches!(
                create(&server, &alice, project.id, &blank).await,
                Err(ProjectError::Invalid(_))
            ));

            std::fs::write(Path::new(&project.worktree_path).join("new.txt"), "new")
                .expect("written");
            let new = CommitNew {
                message: "A new file".to_string(),
            };
            let created = create(&server, &alice, project.id, &new)
                .await
                .expect("committed");
            assert!(!created.commit.is_empty());
            assert!(matches!(
                create(&server, &alice, project.id, &new).await,
                Err(ProjectError::Worktree(_))
            ));
        })
        .await;
    }
}
