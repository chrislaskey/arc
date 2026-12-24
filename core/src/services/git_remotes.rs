//! A repository's git remotes: which one is a GitHub repository, and
//! fetching a branch from it into a local branch of the same name. Used
//! to make a project from a pull request, see `app::pull_requests`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::process::Command;

/// The only host a remote is matched on.
const GITHUB_HOST: &str = "github.com";

/// Why a remote could not be read or a branch fetched, in git's words
/// where it said.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GitRemoteError {
    #[error("could not run git: {0}")]
    GitMissing(String),
    #[error("{0} is not a valid branch name")]
    BranchInvalid(String),
    #[error("fetching {0} failed: {1}")]
    FetchFailed(String, String),
    #[error("git {0} failed: {1}")]
    Failed(&'static str, String),
}

/// What fetching a branch did to the local branch of its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum BranchFetched {
    /// There was none, so one was made, tracking the remote's.
    Created,
    /// It had the remote's commits already.
    UpToDate,
    /// It was behind, and now has the remote's commits.
    FastForwarded,
    /// It was left as it was, for the reason given.
    KeptLocal { reason: String },
}

/// The owner and name of the GitHub repository a remote's URL points at,
/// lowercased: `https://github.com/o/r(.git)`, `git@github.com:o/r(.git)`
/// or `ssh://git@github.com/o/r(.git)`.
pub fn github_repository_of(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let path = url.strip_prefix("git@github.com:").or_else(|| {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .or_else(|| url.strip_prefix("ssh://"))?;
        let rest = rest.split_once('@').map_or(rest, |(_, host)| host);
        let (host, path) = rest.split_once('/')?;
        (host.eq_ignore_ascii_case(GITHUB_HOST)).then_some(path)
    })?;
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    Some((owner.to_lowercase(), name.to_lowercase()))
}

/// The name of the repository's first remote on the GitHub repository
/// `owner/name`, compared without case.
pub async fn find_github(
    repository: &Path,
    owner: &str,
    name: &str,
) -> Result<Option<String>, GitRemoteError> {
    // Exits 1 when there are no remotes.
    let Ok(listed) = run_git(
        repository,
        &["config", "--get-regexp", r"^remote\..*\.url$"],
    )
    .await?
    else {
        return Ok(None);
    };
    let wanted = (owner.to_lowercase(), name.to_lowercase());
    Ok(listed.lines().find_map(|line| {
        let (key, url) = line.split_once(' ')?;
        let remote = key.strip_prefix("remote.")?.strip_suffix(".url")?;
        (github_repository_of(url).as_ref() == Some(&wanted)).then(|| remote.to_string())
    }))
}

/// Fetches the remote's branch, then makes or fast-forwards the local
/// branch of its name. A local branch with commits the remote's lacks,
/// or one checked out, is kept as it is.
pub async fn fetch_branch(
    repository: &Path,
    remote: &str,
    branch: &str,
) -> Result<BranchFetched, GitRemoteError> {
    let branch_checked = run_git(repository, &["check-ref-format", "--branch", branch]).await?;
    if branch.starts_with('-') || branch_checked.is_err() {
        return Err(GitRemoteError::BranchInvalid(branch.to_string()));
    }
    let tracking = format!("refs/remotes/{remote}/{branch}");
    let refspec = format!("+refs/heads/{branch}:{tracking}");
    run_git(repository, &["fetch", "--no-tags", "--", remote, &refspec])
        .await?
        .map_err(|stderr| GitRemoteError::FetchFailed(branch.to_string(), stderr))?;
    let local = format!("refs/heads/{branch}");
    let local_commit = run_git(repository, &["rev-parse", "--verify", "--quiet", &local]).await?;
    let Ok(local_commit) = local_commit else {
        let upstream = format!("{remote}/{branch}");
        run_git(repository, &["branch", "--track", "--", branch, &upstream])
            .await?
            .map_err(|stderr| GitRemoteError::Failed("branch --track", stderr))?;
        return Ok(BranchFetched::Created);
    };
    let remote_commit = run_git(repository, &["rev-parse", &tracking])
        .await?
        .map_err(|stderr| GitRemoteError::Failed("rev-parse", stderr))?;
    if local_commit.trim() == remote_commit.trim() {
        return Ok(BranchFetched::UpToDate);
    }
    let behind = run_git(
        repository,
        &["merge-base", "--is-ancestor", &local, &tracking],
    )
    .await?
    .is_ok();
    if !behind {
        return Ok(BranchFetched::KeptLocal {
            reason: "it has commits the pull request doesn't".to_string(),
        });
    }
    // `git branch -f` refuses a branch checked out in any worktree.
    match run_git(repository, &["branch", "-f", "--", branch, &tracking]).await? {
        Ok(_) => Ok(BranchFetched::FastForwarded),
        Err(stderr) => Ok(BranchFetched::KeptLocal { reason: stderr }),
    }
}

/// Runs git in the directory: its output when it succeeds, else what it
/// said on stderr; an error when git could not run at all.
async fn run_git(
    directory: &Path,
    args: &[&str],
) -> Result<Result<String, String>, GitRemoteError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .await
        .map_err(|error| GitRemoteError::GitMissing(error.to_string()))?;
    if output.status.success() {
        Ok(Ok(String::from_utf8_lossy(&output.stdout).into_owned()))
    } else {
        Ok(Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::git_diffs::tests::git;
    use crate::services::git_worktrees::tests::init_repository;

    #[test]
    fn git_remotes_github_repository_of_each_url_form() {
        let arc = Some(("chrislaskey".to_string(), "arc".to_string()));
        assert_eq!(
            github_repository_of("https://github.com/chrislaskey/arc.git"),
            arc
        );
        assert_eq!(
            github_repository_of("https://github.com/ChrisLaskey/Arc"),
            arc
        );
        assert_eq!(
            github_repository_of("git@github.com:chrislaskey/arc.git"),
            arc
        );
        assert_eq!(
            github_repository_of("ssh://git@github.com/chrislaskey/arc"),
            arc
        );
        assert_eq!(
            github_repository_of("https://gitlab.com/chrislaskey/arc"),
            None
        );
        assert_eq!(github_repository_of("https://github.com/chrislaskey"), None);
        assert_eq!(github_repository_of("/srv/git/arc.git"), None);
    }

    /// A clone of a repository with a `feature` branch, its remote named
    /// `origin` on the GitHub repository `chrislaskey/arc`.
    async fn clone_with_feature(parent: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let upstream = init_repository(parent, "upstream").await;
        git(&upstream, &["checkout", "-q", "-b", "feature"]).await;
        std::fs::write(upstream.join("one.txt"), "one").expect("written");
        git(&upstream, &["add", "one.txt"]).await;
        git(&upstream, &["commit", "-q", "-m", "one"]).await;
        git(&upstream, &["checkout", "-q", "main"]).await;
        let clone = parent.join("clone");
        let upstream_text = upstream.display().to_string();
        let clone_text = clone.display().to_string();
        git(parent, &["clone", "-q", &upstream_text, &clone_text]).await;
        git(&clone, &["config", "user.email", "test@example.com"]).await;
        git(&clone, &["config", "user.name", "Test"]).await;
        git(
            &clone,
            &[
                "remote",
                "add",
                "github",
                "git@github.com:chrislaskey/arc.git",
            ],
        )
        .await;
        (upstream, clone)
    }

    #[tokio::test]
    async fn git_remotes_find_github_by_owner_and_name() {
        let folder = tempfile::tempdir().expect("a folder");
        let (_, clone) = clone_with_feature(folder.path()).await;
        assert_eq!(
            find_github(&clone, "ChrisLaskey", "arc").await,
            Ok(Some("github".to_string()))
        );
        assert_eq!(find_github(&clone, "someone", "arc").await, Ok(None));
        let bare = init_repository(folder.path(), "no-remotes").await;
        assert_eq!(find_github(&bare, "chrislaskey", "arc").await, Ok(None));
    }

    #[tokio::test]
    async fn git_remotes_fetch_branch_creates_then_fast_forwards_then_keeps_local_commits() {
        let folder = tempfile::tempdir().expect("a folder");
        let (upstream, clone) = clone_with_feature(folder.path()).await;

        assert_eq!(
            fetch_branch(&clone, "origin", "feature").await,
            Ok(BranchFetched::Created)
        );
        assert_eq!(
            fetch_branch(&clone, "origin", "feature").await,
            Ok(BranchFetched::UpToDate)
        );

        git(&upstream, &["checkout", "-q", "feature"]).await;
        std::fs::write(upstream.join("two.txt"), "two").expect("written");
        git(&upstream, &["add", "two.txt"]).await;
        git(&upstream, &["commit", "-q", "-m", "two"]).await;
        assert_eq!(
            fetch_branch(&clone, "origin", "feature").await,
            Ok(BranchFetched::FastForwarded)
        );
        let log = git(&clone, &["log", "--format=%s", "feature"]).await;
        assert!(log.starts_with("two"), "{log}");

        git(&clone, &["checkout", "-q", "feature"]).await;
        std::fs::write(clone.join("three.txt"), "three").expect("written");
        git(&clone, &["add", "three.txt"]).await;
        git(&clone, &["commit", "-q", "-m", "three"]).await;
        let kept = fetch_branch(&clone, "origin", "feature").await;
        assert!(
            matches!(kept, Ok(BranchFetched::KeptLocal { .. })),
            "{kept:?}"
        );

        assert!(matches!(
            fetch_branch(&clone, "origin", "missing").await,
            Err(GitRemoteError::FetchFailed(..))
        ));
        assert!(matches!(
            fetch_branch(&clone, "origin", "-x").await,
            Err(GitRemoteError::BranchInvalid(_))
        ));
    }

    #[tokio::test]
    async fn git_remotes_fetch_branch_keeps_a_checked_out_branch() {
        let folder = tempfile::tempdir().expect("a folder");
        let (upstream, clone) = clone_with_feature(folder.path()).await;
        fetch_branch(&clone, "origin", "feature")
            .await
            .expect("fetched");
        git(&clone, &["checkout", "-q", "feature"]).await;
        git(&upstream, &["checkout", "-q", "feature"]).await;
        std::fs::write(upstream.join("two.txt"), "two").expect("written");
        git(&upstream, &["add", "two.txt"]).await;
        git(&upstream, &["commit", "-q", "-m", "two"]).await;

        let kept = fetch_branch(&clone, "origin", "feature").await;
        assert!(
            matches!(kept, Ok(BranchFetched::KeptLocal { .. })),
            "{kept:?}"
        );
    }
}
