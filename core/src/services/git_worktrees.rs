//! The git worktrees projects work in: `<repository>/.worktrees/<branch>`,
//! added with the person's own `git`. Brought over from Code Reviewer's
//! `services/git_worktree.rs`. Arc never edits `.gitignore`: the
//! `.worktrees` folder goes in the repository's local excludes,
//! `.git/info/exclude`, so it never shows as untracked.

use std::path::{Path, PathBuf};

use thiserror::Error;
use tokio::process::Command;

/// Where the worktrees go, under the repository's main checkout.
const WORKTREES_DIRECTORY: &str = ".worktrees";

/// Why a worktree could not be added, in git's words where it said.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GitWorktreeError {
    #[error("could not run git: {0}")]
    GitMissing(String),
    #[error("{0} has no commits yet, so there is nothing to start a branch from")]
    NoCommits(String),
    #[error("{0} is not a valid branch name")]
    BranchInvalid(String),
    #[error("{0} has no branch named {1} to start from")]
    BaseBranchMissing(String, String),
    #[error("{0} already exists")]
    PathExists(String),
    #[error("git worktree add failed: {0}")]
    AddFailed(String),
}

/// A worktree `add` made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedWorktree {
    pub path: PathBuf,
    /// Whether the branch was made, rather than checked out because it
    /// was there already.
    pub branch_created: bool,
}

/// Where `add` puts the worktree for the branch: a folder per branch,
/// `/` in its name kept as nested folders, as git does for refs.
pub fn path_for(repository: &Path, branch: &str) -> PathBuf {
    repository.join(WORKTREES_DIRECTORY).join(branch)
}

/// Adds the worktree `path_for(repository, branch)` on the branch, made
/// from `base_branch` unless it is there already.
pub async fn add(
    repository: &Path,
    branch: &str,
    base_branch: &str,
) -> Result<AddedWorktree, GitWorktreeError> {
    let shown = repository.display().to_string();
    if run_git(repository, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .await?
        .is_err()
    {
        return Err(GitWorktreeError::NoCommits(shown));
    }
    let branch_checked = run_git(repository, &["check-ref-format", "--branch", branch]).await?;
    if branch.starts_with('-') || branch_checked.is_err() {
        return Err(GitWorktreeError::BranchInvalid(branch.to_string()));
    }
    let path = path_for(repository, branch);
    if tokio::fs::metadata(&path).await.is_ok() {
        return Err(GitWorktreeError::PathExists(path.display().to_string()));
    }
    let branch_reference = format!("refs/heads/{branch}");
    let branch_exists = run_git(
        repository,
        &["show-ref", "--verify", "--quiet", &branch_reference],
    )
    .await?
    .is_ok();
    if !branch_exists {
        let base_commit = format!("{base_branch}^{{commit}}");
        let base_found = run_git(
            repository,
            &["rev-parse", "--verify", "--quiet", &base_commit],
        )
        .await?
        .is_ok();
        if base_branch.starts_with('-') || !base_found {
            return Err(GitWorktreeError::BaseBranchMissing(
                shown,
                base_branch.to_string(),
            ));
        }
    }
    let path_text = path.display().to_string();
    let args: Vec<&str> = if branch_exists {
        vec!["worktree", "add", "--", &path_text, branch]
    } else {
        vec![
            "worktree",
            "add",
            "-b",
            branch,
            "--",
            &path_text,
            base_branch,
        ]
    };
    run_git(repository, &args)
        .await?
        .map_err(GitWorktreeError::AddFailed)?;
    exclude_worktrees_directory(repository).await;
    Ok(AddedWorktree {
        path,
        branch_created: !branch_exists,
    })
}

/// Adds `/.worktrees/` to the repository's local excludes, unless git
/// ignores it already. A failure is logged: the worktree works anyway.
async fn exclude_worktrees_directory(repository: &Path) {
    let ignored = run_git(
        repository,
        &["check-ignore", "--quiet", WORKTREES_DIRECTORY],
    )
    .await
    .is_ok_and(|answer| answer.is_ok());
    if ignored {
        return;
    }
    let common_directory = match run_git(
        repository,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .await
    {
        Ok(Ok(directory)) => PathBuf::from(directory.trim()),
        Ok(Err(error)) => {
            tracing::warn!("no git directory for {}: {error}", repository.display());
            return;
        }
        Err(error) => {
            tracing::warn!("no git directory for {}: {error}", repository.display());
            return;
        }
    };
    let exclude_file = common_directory.join("info").join("exclude");
    let mut contents = tokio::fs::read_to_string(&exclude_file)
        .await
        .unwrap_or_default();
    if !contents.is_empty() && !contents.ends_with('\n') {
        contents.push('\n');
    }
    contents.push_str(&format!("/{WORKTREES_DIRECTORY}/\n"));
    if let Some(parent) = exclude_file.parent()
        && let Err(error) = tokio::fs::create_dir_all(parent).await
    {
        tracing::warn!("could not make {}: {error}", parent.display());
        return;
    }
    if let Err(error) = tokio::fs::write(&exclude_file, contents).await {
        tracing::warn!("could not write {}: {error}", exclude_file.display());
    }
}

/// Runs git in the directory: its output when it succeeds, else what it
/// said on stderr; an error when git could not run at all.
async fn run_git(
    directory: &Path,
    args: &[&str],
) -> Result<Result<String, String>, GitWorktreeError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .await
        .map_err(|error| GitWorktreeError::GitMissing(error.to_string()))?;
    if output.status.success() {
        Ok(Ok(String::from_utf8_lossy(&output.stdout).into_owned()))
    } else {
        Ok(Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A repository with one commit on `main`, in `parent`.
    pub(crate) async fn init_repository(parent: &Path, name: &str) -> PathBuf {
        let root = parent.join(name);
        std::fs::create_dir_all(&root).expect("the directory is made");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "test@example.com"],
            &["config", "user.name", "Test"],
        ] {
            git(&root, args).await;
        }
        std::fs::write(root.join("README.md"), "").expect("the file is written");
        git(&root, &["add", "README.md"]).await;
        git(&root, &["commit", "-q", "-m", "Initial commit"]).await;
        root
    }

    async fn git(root: &Path, args: &[&str]) -> String {
        run_git(root, args)
            .await
            .expect("git runs")
            .unwrap_or_else(|stderr| panic!("git {args:?} failed: {stderr}"))
    }

    #[tokio::test]
    async fn git_worktrees_add_on_a_new_branch_then_an_existing_one() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;

        let added = add(&repository, "feature/one", "main")
            .await
            .expect("added");
        assert!(added.branch_created);
        assert_eq!(added.path, repository.join(".worktrees/feature/one"));
        assert!(added.path.join("README.md").exists());
        let exclude =
            std::fs::read_to_string(repository.join(".git/info/exclude")).expect("the excludes");
        assert!(exclude.contains("/.worktrees/"));
        assert!(!repository.join(".gitignore").exists(), "never .gitignore");

        git(&repository, &["branch", "two"]).await;
        let existing = add(&repository, "two", "nowhere").await.expect("added");
        assert!(!existing.branch_created, "checked out, base not needed");
    }

    #[tokio::test]
    async fn git_worktrees_add_refuses_a_bad_branch_a_missing_base_and_a_taken_path() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;

        assert!(matches!(
            add(&repository, "two words", "main").await,
            Err(GitWorktreeError::BranchInvalid(_))
        ));
        assert!(matches!(
            add(&repository, "--force", "main").await,
            Err(GitWorktreeError::BranchInvalid(_))
        ));
        assert!(matches!(
            add(&repository, "one", "nowhere").await,
            Err(GitWorktreeError::BaseBranchMissing(_, _))
        ));
        add(&repository, "one", "main").await.expect("added");
        assert!(matches!(
            add(&repository, "one", "main").await,
            Err(GitWorktreeError::PathExists(_))
        ));
    }

    #[tokio::test]
    async fn git_worktrees_add_refuses_a_repository_without_commits() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = folder.path().join("empty");
        std::fs::create_dir_all(&repository).expect("made");
        git(&repository, &["init", "-q"]).await;
        assert!(matches!(
            add(&repository, "one", "main").await,
            Err(GitWorktreeError::NoCommits(_))
        ));
    }
}
