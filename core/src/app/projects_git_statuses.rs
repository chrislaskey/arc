//! The git status of a project's worktree, as the project's page shows
//! it in its Actions menu, without the Code page's whole diff, and
//! whether its folder is gone, as when it was removed outside Arc. Read
//! on the server's disk and never stored; a device asks the server.

use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::data::app_projects::ProjectStatus;
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::git_statuses::{self, GitStatus};
use crate::sync::online_reads;

/// An active project's worktree, as git and the disk see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectGitStatus {
    /// Whether the worktree's folder is gone. Then the project can only
    /// be closed in Arc.
    pub worktree_missing: bool,
    /// `None` when the folder is gone or git could not tell.
    pub git: Option<GitStatus>,
}

/// The project's worktree, `None` when the project is merged or closed.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Option<ProjectGitStatus>, ProjectError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/git_status");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    if project.status != ProjectStatus::Active {
        return Ok(None);
    }
    let worktree = Path::new(&project.worktree_path);
    if projects::worktree_missing(worktree).await {
        return Ok(Some(ProjectGitStatus {
            worktree_missing: true,
            git: None,
        }));
    }
    Ok(Some(ProjectGitStatus {
        worktree_missing: false,
        git: git_statuses::get(worktree).await,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::project_in;
    use crate::app::posts::tests::user;
    use crate::database::with_each_database;
    use crate::deployment::Role;

    #[tokio::test]
    async fn projects_git_statuses_get_reads_the_worktree_or_says_it_is_missing() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;

            let read = get(&deployment, &alice, project.id)
                .await
                .expect("read")
                .expect("active");
            assert!(!read.worktree_missing);
            let git = read.git.expect("a git status");
            assert_eq!(git.branch.as_deref(), Some(project.branch.as_str()));

            std::fs::remove_dir_all(&project.worktree_path).expect("removed");
            let missing = get(&deployment, &alice, project.id)
                .await
                .expect("read")
                .expect("active");
            assert_eq!(
                missing,
                ProjectGitStatus {
                    worktree_missing: true,
                    git: None,
                }
            );
        })
        .await;
    }
}
