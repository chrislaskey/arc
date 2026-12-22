//! Project records: the `Project` schema, its baseline validation, and
//! the reads and writes of `app_projects`. An online table: no device
//! holds it. A project is in a community, and its live members see it.
//! Callers own and commit the transaction. Writes are crate-private:
//! each is an event applied by `app::projects`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::app_sync_changes;
use crate::database::Transaction;
use crate::deployment::Role;

pub const TABLE: &str = "app_projects";
/// The longest name, in characters.
pub const MAX_NAME_LENGTH: usize = 200;

/// Where a project is in its life. Merged and closed projects stay as
/// history, without a worktree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    /// Its worktree is there to work in.
    #[default]
    Active,
    /// Its branch fast-forwarded the base branch, then the worktree was
    /// removed and the branch deleted.
    Merged,
    /// Its worktree was removed and its branch kept.
    Closed,
}

impl ProjectStatus {
    /// The status as the table keeps it.
    pub fn as_str(self) -> &'static str {
        match self {
            ProjectStatus::Active => "active",
            ProjectStatus::Merged => "merged",
            ProjectStatus::Closed => "closed",
        }
    }

    /// The status the table keeps, if it is one.
    pub fn from_stored(stored: &str) -> Option<ProjectStatus> {
        match stored {
            "active" => Some(ProjectStatus::Active),
            "merged" => Some(ProjectStatus::Merged),
            "closed" => Some(ProjectStatus::Closed),
            _ => None,
        }
    }
}

/// One feature: a branch in a git worktree of a repository, in a
/// community. The paths are on the server's machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub community_id: Uuid,
    /// Who created it.
    pub user_id: Uuid,
    pub name: String,
    /// The repository's main checkout.
    pub repository_path: String,
    pub branch: String,
    /// The branch it started from.
    pub base_branch: String,
    pub worktree_path: String,
    /// Where its artifacts go. Arc makes it only when it writes there.
    pub artifacts_directory: String,
    pub status: ProjectStatus,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
    /// When it was deleted; every read skips a deleted project.
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Why a project may not be written.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProjectInvalid {
    #[error("a project needs a name")]
    BlankName,
    #[error("a project's name has {MAX_NAME_LENGTH} characters at most")]
    NameTooLong,
    #[error("a project needs a branch")]
    BlankBranch,
    #[error("a project needs a branch to start from")]
    BlankBaseBranch,
    #[error("a branch name can't start with -")]
    BranchStartsWithDash,
    #[error("a project needs a repository")]
    BlankRepositoryPath,
    #[error("a project needs a worktree")]
    BlankWorktreePath,
    #[error("a project needs an artifacts directory")]
    BlankArtifactsDirectory,
}

/// A project that passed validation, which `create` requires.
pub struct AcceptedProject(Project);

impl AcceptedProject {
    /// Checks the project, with its text fields trimmed as they are kept.
    pub fn new(project: Project) -> Result<AcceptedProject, ProjectInvalid> {
        let name = checked_name(&project.name)?;
        let branch = checked_branch(&project.branch, ProjectInvalid::BlankBranch)?;
        let base_branch = checked_branch(&project.base_branch, ProjectInvalid::BlankBaseBranch)?;
        let repository_path = checked_path(
            &project.repository_path,
            ProjectInvalid::BlankRepositoryPath,
        )?;
        let worktree_path =
            checked_path(&project.worktree_path, ProjectInvalid::BlankWorktreePath)?;
        let artifacts_directory = checked_path(
            &project.artifacts_directory,
            ProjectInvalid::BlankArtifactsDirectory,
        )?;
        Ok(AcceptedProject(Project {
            name,
            branch,
            base_branch,
            repository_path,
            worktree_path,
            artifacts_directory,
            ..project
        }))
    }

    /// The accepted project.
    pub fn row(&self) -> &Project {
        &self.0
    }

    /// The accepted project, owned.
    pub fn into_row(self) -> Project {
        self.0
    }
}

/// The name as it is kept: trimmed, not blank and not too long.
pub fn checked_name(name: &str) -> Result<String, ProjectInvalid> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ProjectInvalid::BlankName);
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(ProjectInvalid::NameTooLong);
    }
    Ok(name.to_string())
}

/// A branch name as it is kept: trimmed, not blank, and never read by
/// git as an option. Git checks the rest when it makes the branch.
fn checked_branch(branch: &str, blank: ProjectInvalid) -> Result<String, ProjectInvalid> {
    let branch = branch.trim();
    if branch.is_empty() {
        return Err(blank);
    }
    if branch.starts_with('-') {
        return Err(ProjectInvalid::BranchStartsWithDash);
    }
    Ok(branch.to_string())
}

fn checked_path(path: &str, blank: ProjectInvalid) -> Result<String, ProjectInvalid> {
    let path = path.trim();
    if path.is_empty() {
        return Err(blank);
    }
    Ok(path.to_string())
}

#[cfg(feature = "postgres")]
mod postgres;
mod sqlite;

macro_rules! query {
    ($tx:expr, $function:ident($($argument:expr),* $(,)?)) => {
        match $tx {
            Transaction::Sqlite(tx) => sqlite::$function(&mut **tx, $($argument),*).await,
            #[cfg(feature = "postgres")]
            Transaction::Postgres(tx) => postgres::$function(&mut **tx, $($argument),*).await,
        }
    };
}

/// The live projects in the community, newest first, with an ID
/// tie-breaker: none unless the user is a live member of it.
pub async fn list_visible_in_community(
    tx: &mut Transaction,
    user_id: Uuid,
    community_id: Uuid,
) -> Result<Vec<Project>, sqlx::Error> {
    query!(tx, list_visible_in_community(user_id, community_id))
}

/// The live project, if the user is a live member of its community.
pub async fn get_visible(
    tx: &mut Transaction,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Project>, sqlx::Error> {
    query!(tx, get_visible(user_id, id))
}

/// The row by its id, whoever sees it, deleted or not.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<Project>, sqlx::Error> {
    query!(tx, get(id))
}

/// Inserts a new row, and records its change in `app_sync_changes` on
/// the server, for the updates, see `docs/design/updates.md`.
pub(crate) async fn create(
    tx: &mut Transaction,
    role: Role,
    project: AcceptedProject,
) -> Result<Project, sqlx::Error> {
    let project = project.into_row();
    app_sync_changes::record(tx, role, TABLE, project.id).await?;
    query!(tx, insert(&project))?;
    Ok(project)
}

/// Sets the project's status, and records its change in
/// `app_sync_changes` on the server. Answers the row as it now is.
pub(crate) async fn update_status(
    tx: &mut Transaction,
    role: Role,
    id: Uuid,
    status: ProjectStatus,
) -> Result<Project, sqlx::Error> {
    app_sync_changes::record(tx, role, TABLE, id).await?;
    query!(tx, update_status(id, status.as_str(), Utc::now()))?;
    get(tx, id).await?.ok_or(sqlx::Error::RowNotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let now = Utc::now();
        Project {
            id: Uuid::now_v7(),
            community_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            name: " Sign-in providers ".to_string(),
            repository_path: "/code/arc".to_string(),
            branch: " sign-in-providers ".to_string(),
            base_branch: "main".to_string(),
            worktree_path: "/code/arc/.worktrees/sign-in-providers".to_string(),
            artifacts_directory: "/code/arc/artifacts/sign-in-providers".to_string(),
            status: ProjectStatus::Active,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    #[test]
    fn projects_accepted_trims_the_text() {
        let accepted = AcceptedProject::new(project())
            .expect("accepted")
            .into_row();
        assert_eq!(accepted.name, "Sign-in providers");
        assert_eq!(accepted.branch, "sign-in-providers");
    }

    #[test]
    fn projects_accepted_refuses_a_blank_name_and_a_dashed_branch() {
        let blank = Project {
            name: "  ".to_string(),
            ..project()
        };
        assert_eq!(
            AcceptedProject::new(blank).err(),
            Some(ProjectInvalid::BlankName)
        );
        let dashed = Project {
            branch: "--force".to_string(),
            ..project()
        };
        assert_eq!(
            AcceptedProject::new(dashed).err(),
            Some(ProjectInvalid::BranchStartsWithDash)
        );
    }
}
