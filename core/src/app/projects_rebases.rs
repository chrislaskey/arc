//! Rebases of a project's branch onto its base branch, by git on the
//! server's machine, so the branch can fast-forward the base on Merge.
//! A conflict aborts the rebase and leaves the worktree as it was. A
//! device asks the server, through its HTTP client, since a rebase is
//! no row of a table.

use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::git_worktrees::{self, RebaseOutcome};

/// What the rebase did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RebaseCreated {
    pub outcome: RebaseOutcome,
}

/// Rebases the project's branch onto the latest of its base branch, on
/// the server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<RebaseCreated, ProjectError> {
    if deployment.role == Role::Device {
        return Err(ProjectError::Rejected("online_only".to_string()));
    }
    let project = projects::get_active(deployment, user, project_id).await?;
    let outcome = git_worktrees::rebase(
        Path::new(&project.worktree_path),
        &project.branch,
        &project.base_branch,
    )
    .await
    .map_err(|error| ProjectError::Worktree(error.to_string()))?;
    Ok(RebaseCreated { outcome })
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    project_id: Uuid,
) -> Result<RebaseCreated, ProjectError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let path = format!("/api/projects/{project_id}/rebases");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, None)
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
    use crate::services::git_diffs::tests::git;

    #[tokio::test]
    async fn projects_rebases_create_rebases_onto_the_base_branch() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let alice = user(&server, "alice@example.com").await;
            let folder = tempfile::tempdir().expect("a folder");
            let project = project_in(&server, &alice, folder.path()).await;
            let created = create(&server, &alice, project.id).await.expect("rebased");
            assert_eq!(created.outcome, RebaseOutcome::AlreadyUpToDate);

            let repository = Path::new(&project.repository_path);
            std::fs::write(repository.join("main.txt"), "main").expect("written");
            git(repository, &["add", "main.txt"]).await;
            git(repository, &["commit", "-q", "-m", "On main"]).await;
            let created = create(&server, &alice, project.id).await.expect("rebased");
            assert_eq!(created.outcome, RebaseOutcome::Rebased);
            assert!(Path::new(&project.worktree_path).join("main.txt").exists());
        })
        .await;
    }
}
