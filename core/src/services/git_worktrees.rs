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

/// Why a worktree could not be added, committed, rebased, merged or
/// removed, in git's words where it said.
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
    #[error("there are no changes to commit")]
    NothingToCommit,
    #[error("{0} has uncommitted changes, commit or remove them first")]
    Uncommitted(String),
    #[error("{0} is not a local branch")]
    BranchMissing(String),
    #[error("{0} cannot fast-forward {1}, rebase it onto {1} first")]
    NotFastForward(String, String),
    #[error("rebasing {0} onto {1} failed: {2}. {3}")]
    RebaseFailed(String, String, String, &'static str),
    #[error("git {0} failed: {1}")]
    Failed(&'static str, String),
}

/// What a rebase did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RebaseOutcome {
    Rebased,
    /// The branch had every commit of the other already.
    AlreadyUpToDate,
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

/// Stages every change in the worktree and commits it with the message.
/// Answers the new commit's short hash.
pub async fn commit_all(worktree: &Path, message: &str) -> Result<String, GitWorktreeError> {
    run_git(worktree, &["add", "--all"])
        .await?
        .map_err(|stderr| GitWorktreeError::Failed("add", stderr))?;
    if run_git(worktree, &["diff", "--cached", "--quiet"])
        .await?
        .is_ok()
    {
        return Err(GitWorktreeError::NothingToCommit);
    }
    run_git(worktree, &["commit", "--message", message])
        .await?
        .map_err(|stderr| GitWorktreeError::Failed("commit", stderr))?;
    run_git(worktree, &["rev-parse", "--short", "HEAD"])
        .await?
        .map(|stdout| stdout.trim().to_string())
        .map_err(|stderr| GitWorktreeError::Failed("rev-parse", stderr))
}

/// Rebases the worktree's branch onto the local branch `onto`. Refuses
/// uncommitted changes. On a conflict the rebase is aborted, so the
/// worktree is left as it was.
pub async fn rebase(
    worktree: &Path,
    branch: &str,
    onto: &str,
) -> Result<RebaseOutcome, GitWorktreeError> {
    let onto_reference = local_branch(worktree, onto).await?;
    refuse_uncommitted(worktree, branch).await?;
    let behind = run_git(
        worktree,
        &[
            "rev-list",
            "--count",
            &format!("{branch}..{onto_reference}"),
        ],
    )
    .await?
    .map_err(|stderr| GitWorktreeError::Failed("rev-list", stderr))?;
    if behind.trim() == "0" {
        return Ok(RebaseOutcome::AlreadyUpToDate);
    }
    if let Err(stderr) = run_git(worktree, &["rebase", &onto_reference]).await? {
        let aborted = run_git(worktree, &["rebase", "--abort"]).await?.is_ok();
        let left = if aborted {
            "The rebase was aborted and the worktree is as it was"
        } else {
            "The rebase could not be aborted, run `git rebase --abort` in the worktree"
        };
        return Err(GitWorktreeError::RebaseFailed(
            branch.to_string(),
            onto.to_string(),
            stderr,
            left,
        ));
    }
    Ok(RebaseOutcome::Rebased)
}

/// Fast-forwards `into` with the worktree's branch, so `into` never gets
/// a merge commit or a conflict, then removes the worktree and deletes
/// the branch. Where `into` is checked out, in the main checkout or
/// another worktree, the merge runs there; elsewhere the branch is
/// moved. Refuses uncommitted changes, which would be lost.
pub async fn merge(
    repository: &Path,
    worktree: &Path,
    branch: &str,
    into: &str,
) -> Result<(), GitWorktreeError> {
    refuse_uncommitted(worktree, branch).await?;
    let into_reference = local_branch(repository, into).await?;
    let into_commit = run_git(repository, &["rev-parse", &into_reference])
        .await?
        .map(|stdout| stdout.trim().to_string())
        .map_err(|stderr| GitWorktreeError::Failed("rev-parse", stderr))?;
    let fast_forward = run_git(
        repository,
        &["merge-base", "--is-ancestor", &into_commit, branch],
    )
    .await?
    .is_ok();
    if !fast_forward {
        return Err(GitWorktreeError::NotFastForward(
            branch.to_string(),
            into.to_string(),
        ));
    }
    match checkout_of(repository, into).await? {
        Some(checkout) => run_git(&checkout, &["merge", "--ff-only", "--", branch])
            .await?
            .map_err(|stderr| GitWorktreeError::Failed("merge", stderr))?,
        None => run_git(
            repository,
            &[
                "update-ref",
                "-m",
                &format!("merge {branch}: Fast-forward"),
                &into_reference,
                branch,
                &into_commit,
            ],
        )
        .await?
        .map_err(|stderr| GitWorktreeError::Failed("update-ref", stderr))?,
    };
    remove_worktree(repository, worktree).await?;
    // `-D` since `-d` checks the main checkout's HEAD, which may be
    // another branch; `into` has every commit of `branch` now.
    run_git(repository, &["branch", "-D", "--", branch])
        .await?
        .map(|_| ())
        .map_err(|stderr| GitWorktreeError::Failed("branch -D", stderr))
}

/// Removes the worktree and keeps its branch, to check out later.
/// Refuses uncommitted changes.
pub async fn remove(
    repository: &Path,
    worktree: &Path,
    branch: &str,
) -> Result<(), GitWorktreeError> {
    refuse_uncommitted(worktree, branch).await?;
    remove_worktree(repository, worktree).await
}

/// Forgets the repository's worktrees whose folders are gone, as one
/// removed outside Arc.
pub async fn prune(repository: &Path) -> Result<(), GitWorktreeError> {
    run_git(repository, &["worktree", "prune"])
        .await?
        .map(|_| ())
        .map_err(|stderr| GitWorktreeError::Failed("worktree prune", stderr))
}

/// Ignored files in the worktree, like build output, go with it.
async fn remove_worktree(repository: &Path, worktree: &Path) -> Result<(), GitWorktreeError> {
    let worktree = worktree.display().to_string();
    run_git(repository, &["worktree", "remove", "--", &worktree])
        .await?
        .map(|_| ())
        .map_err(|stderr| GitWorktreeError::Failed("worktree remove", stderr))
}

async fn refuse_uncommitted(worktree: &Path, branch: &str) -> Result<(), GitWorktreeError> {
    let changes = run_git(worktree, &["status", "--porcelain"])
        .await?
        .map_err(|stderr| GitWorktreeError::Failed("status", stderr))?;
    if changes.trim().is_empty() {
        Ok(())
    } else {
        Err(GitWorktreeError::Uncommitted(branch.to_string()))
    }
}

/// `refs/heads/<branch>`, when it is a local branch.
async fn local_branch(directory: &Path, branch: &str) -> Result<String, GitWorktreeError> {
    let reference = format!("refs/heads/{branch}");
    run_git(directory, &["rev-parse", "--verify", "--quiet", &reference])
        .await?
        .map(|_| reference)
        .map_err(|_| GitWorktreeError::BranchMissing(branch.to_string()))
}

/// The checkout, main or a worktree, that has the branch checked out.
async fn checkout_of(repository: &Path, branch: &str) -> Result<Option<PathBuf>, GitWorktreeError> {
    let listed = run_git(repository, &["worktree", "list", "--porcelain"])
        .await?
        .map_err(|stderr| GitWorktreeError::Failed("worktree list", stderr))?;
    let wanted = format!("branch refs/heads/{branch}");
    let mut path = None;
    for line in listed.lines() {
        if let Some(found) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(found));
        } else if line == wanted {
            return Ok(path);
        }
    }
    Ok(None)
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

    /// Writes the file in the directory and commits it there.
    async fn commit_file(directory: &Path, name: &str, contents: &str) {
        std::fs::write(directory.join(name), contents).expect("the file is written");
        git(directory, &["add", name]).await;
        git(directory, &["commit", "-q", "-m", name]).await;
    }

    #[tokio::test]
    async fn git_worktrees_commit_all_commits_every_change_and_refuses_none() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;
        let worktree = add(&repository, "one", "main").await.expect("added").path;
        std::fs::write(worktree.join("new.txt"), "new").expect("written");
        std::fs::write(worktree.join("README.md"), "changed").expect("written");

        let commit = commit_all(&worktree, "Both files")
            .await
            .expect("committed");
        assert_eq!(
            git(&worktree, &["rev-parse", "--short", "HEAD"])
                .await
                .trim(),
            commit
        );
        assert_eq!(git(&worktree, &["status", "--porcelain"]).await, "");
        assert_eq!(
            commit_all(&worktree, "Again").await,
            Err(GitWorktreeError::NothingToCommit)
        );
    }

    #[tokio::test]
    async fn git_worktrees_rebase_onto_a_moved_branch_and_abort_on_a_conflict() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;
        let worktree = add(&repository, "one", "main").await.expect("added").path;
        commit_file(&worktree, "one.txt", "one").await;
        assert_eq!(
            rebase(&worktree, "one", "main").await,
            Ok(RebaseOutcome::AlreadyUpToDate)
        );

        commit_file(&repository, "main.txt", "main").await;
        assert_eq!(
            rebase(&worktree, "one", "main").await,
            Ok(RebaseOutcome::Rebased)
        );
        assert!(worktree.join("main.txt").exists());

        commit_file(&repository, "one.txt", "main's").await;
        let before = git(&worktree, &["rev-parse", "HEAD"]).await;
        assert!(matches!(
            rebase(&worktree, "one", "main").await,
            Err(GitWorktreeError::RebaseFailed(_, _, _, _))
        ));
        assert_eq!(git(&worktree, &["rev-parse", "HEAD"]).await, before);

        std::fs::write(worktree.join("dirty.txt"), "").expect("written");
        assert!(matches!(
            rebase(&worktree, "one", "main").await,
            Err(GitWorktreeError::Uncommitted(_))
        ));
        assert!(matches!(
            rebase(&worktree, "one", "nowhere").await,
            Err(GitWorktreeError::BranchMissing(_))
        ));
    }

    #[tokio::test]
    async fn git_worktrees_merge_fast_forwards_then_removes_the_worktree_and_branch() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;
        let worktree = add(&repository, "one", "main").await.expect("added").path;
        commit_file(&worktree, "one.txt", "one").await;
        std::fs::write(worktree.join("dirty.txt"), "").expect("written");
        assert!(matches!(
            merge(&repository, &worktree, "one", "main").await,
            Err(GitWorktreeError::Uncommitted(_))
        ));
        std::fs::remove_file(worktree.join("dirty.txt")).expect("removed");

        merge(&repository, &worktree, "one", "main")
            .await
            .expect("merged");
        assert!(repository.join("one.txt").exists(), "main checkout moved");
        assert!(!worktree.exists());
        assert!(
            local_branch(&repository, "one").await.is_err(),
            "the branch is deleted"
        );
    }

    #[tokio::test]
    async fn git_worktrees_merge_moves_a_branch_checked_out_nowhere_and_refuses_a_diverged_one() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;
        git(&repository, &["branch", "base"]).await;
        let worktree = add(&repository, "one", "base").await.expect("added").path;
        commit_file(&worktree, "one.txt", "one").await;
        merge(&repository, &worktree, "one", "base")
            .await
            .expect("merged");
        let base = git(&repository, &["log", "--format=%s", "-1", "base"]).await;
        assert_eq!(base.trim(), "one.txt");

        let worktree = add(&repository, "two", "main").await.expect("added").path;
        commit_file(&worktree, "two.txt", "two").await;
        commit_file(&repository, "main.txt", "main").await;
        assert!(matches!(
            merge(&repository, &worktree, "two", "main").await,
            Err(GitWorktreeError::NotFastForward(_, _))
        ));
        assert!(worktree.exists(), "nothing removed");
    }

    #[tokio::test]
    async fn git_worktrees_remove_keeps_the_branch() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = init_repository(folder.path(), "repo").await;
        let worktree = add(&repository, "one", "main").await.expect("added").path;
        std::fs::write(worktree.join("dirty.txt"), "").expect("written");
        assert!(matches!(
            remove(&repository, &worktree, "one").await,
            Err(GitWorktreeError::Uncommitted(_))
        ));
        std::fs::remove_file(worktree.join("dirty.txt")).expect("removed");

        remove(&repository, &worktree, "one")
            .await
            .expect("removed");
        assert!(!worktree.exists());
        assert!(local_branch(&repository, "one").await.is_ok());
    }
}
