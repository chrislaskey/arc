//! What a worktree changed since its branch left its base branch, read
//! with the person's own `git`: the merge base, the changed paths
//! (commits, staged and unstaged changes, and untracked files) and a
//! file's text in a commit. Brought over from Code Reviewer's
//! `services/git.rs`, async.

use std::path::Path;

use thiserror::Error;
use tokio::process::Command;

/// Why the changes could not be read, in git's words where it said.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GitDiffError {
    #[error("could not run git: {0}")]
    GitMissing(String),
    #[error("there is no branch or commit named {0}")]
    BaseMissing(String),
    #[error("git failed: {0}")]
    Failed(String),
    #[error("git answered something unexpected: {0}")]
    UnexpectedOutput(String),
    #[error("could not read {0}: {1}")]
    ReadFailed(String, String),
}

/// What happened to a path between the base and the working tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangedPathStatus {
    Added,
    Modified,
    Removed,
    Renamed,
}

/// One path that differs between the base and the working tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedPath {
    /// The path in the working tree, or in the base when removed.
    pub path: String,
    /// The path in the base. Only set when the file was renamed.
    pub previous_path: Option<String>,
    pub status: ChangedPathStatus,
}

/// A file's contents: its text, or none when it is binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileContents {
    Text(String),
    Binary,
}

/// Where the branch left `base_branch`, as a full commit id: the
/// commit a pull request compares from.
pub async fn merge_base(directory: &Path, base_branch: &str) -> Result<String, GitDiffError> {
    let missing = || GitDiffError::BaseMissing(base_branch.to_string());
    if base_branch.is_empty() || base_branch.starts_with('-') {
        return Err(missing());
    }
    let base_commit = format!("{base_branch}^{{commit}}");
    let base = run_git(
        directory,
        &["rev-parse", "--verify", "--quiet", &base_commit],
    )
    .await?
    .map_err(|_| missing())?;
    let merge_base = run_git(directory, &["merge-base", base.trim(), "HEAD"])
        .await?
        .map_err(GitDiffError::Failed)?;
    Ok(merge_base.trim().to_string())
}

/// The commit the worktree is at, `HEAD`, as a full commit id.
pub async fn head_commit(directory: &Path) -> Result<String, GitDiffError> {
    let head = run_git(directory, &["rev-parse", "--verify", "HEAD"])
        .await?
        .map_err(GitDiffError::Failed)?;
    Ok(head.trim().to_string())
}

/// Every path that differs between `base_commit` and the working tree,
/// renames followed, with untracked files as added. Sorted by path.
pub async fn changed_paths(
    directory: &Path,
    base_commit: &str,
) -> Result<Vec<ChangedPath>, GitDiffError> {
    // A full commit id from `merge_base`, so never read as an option.
    let changed = run_git(
        directory,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "--name-status",
            "-z",
            "-M",
            "--no-ext-diff",
            "--no-color",
            base_commit,
        ],
    )
    .await?
    .map_err(GitDiffError::Failed)?;
    let mut paths = parse_name_status(&changed)?;

    let untracked = run_git(
        directory,
        &["ls-files", "-z", "--others", "--exclude-standard"],
    )
    .await?
    .map_err(GitDiffError::Failed)?;
    paths.extend(
        untracked
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(|path| ChangedPath {
                path: path.to_string(),
                previous_path: None,
                status: ChangedPathStatus::Added,
            }),
    );
    paths.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(paths)
}

/// The file as it was in the commit.
pub async fn file_at_commit(
    directory: &Path,
    commit: &str,
    path: &str,
) -> Result<FileContents, GitDiffError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(["show", &format!("{commit}:{path}")])
        .output()
        .await
        .map_err(|error| GitDiffError::GitMissing(error.to_string()))?;
    if !output.status.success() {
        return Err(GitDiffError::Failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(contents_of(output.stdout))
}

/// The file as it is now in the working tree.
pub async fn file_in_working_tree(
    directory: &Path,
    path: &str,
) -> Result<FileContents, GitDiffError> {
    let bytes = tokio::fs::read(directory.join(path))
        .await
        .map_err(|error| GitDiffError::ReadFailed(path.to_string(), error.to_string()))?;
    Ok(contents_of(bytes))
}

/// Text when the bytes are UTF-8 without a zero byte, as git judges a
/// binary file by a zero byte.
fn contents_of(bytes: Vec<u8>) -> FileContents {
    if bytes.contains(&0) {
        return FileContents::Binary;
    }
    match String::from_utf8(bytes) {
        Ok(text) => FileContents::Text(text),
        Err(_) => FileContents::Binary,
    }
}

/// Reads `git diff --name-status -z`: `M\0path\0` and `R100\0old\0new\0`.
fn parse_name_status(output: &str) -> Result<Vec<ChangedPath>, GitDiffError> {
    let mut fields = output.split('\0').filter(|field| !field.is_empty());
    let mut paths = Vec::new();
    while let Some(code) = fields.next() {
        let mut next_path = || {
            fields
                .next()
                .map(str::to_string)
                .ok_or_else(|| GitDiffError::UnexpectedOutput(format!("no path after {code}")))
        };
        let changed = match code.chars().next() {
            Some('A') => ChangedPath {
                path: next_path()?,
                previous_path: None,
                status: ChangedPathStatus::Added,
            },
            Some('D') => ChangedPath {
                path: next_path()?,
                previous_path: None,
                status: ChangedPathStatus::Removed,
            },
            Some('R' | 'C') => {
                let previous_path = next_path()?;
                ChangedPath {
                    path: next_path()?,
                    previous_path: Some(previous_path),
                    status: ChangedPathStatus::Renamed,
                }
            }
            Some('M' | 'T' | 'U' | 'X') => ChangedPath {
                path: next_path()?,
                previous_path: None,
                status: ChangedPathStatus::Modified,
            },
            _ => return Err(GitDiffError::UnexpectedOutput(code.to_string())),
        };
        paths.push(changed);
    }
    Ok(paths)
}

/// Runs git in the directory: its output when it succeeds, else what it
/// said on stderr; an error when git could not run at all.
async fn run_git(directory: &Path, args: &[&str]) -> Result<Result<String, String>, GitDiffError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .await
        .map_err(|error| GitDiffError::GitMissing(error.to_string()))?;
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
    use crate::services::git_worktrees::tests::init_repository;

    pub(crate) async fn git(root: &Path, args: &[&str]) -> String {
        run_git(root, args)
            .await
            .expect("git runs")
            .unwrap_or_else(|stderr| panic!("git {args:?} failed: {stderr}"))
    }

    fn statuses(paths: &[ChangedPath]) -> Vec<(&str, ChangedPathStatus)> {
        paths
            .iter()
            .map(|changed| (changed.path.as_str(), changed.status))
            .collect()
    }

    #[tokio::test]
    async fn git_diffs_list_commits_staged_unstaged_and_untracked_since_the_merge_base() {
        let folder = tempfile::tempdir().expect("a folder");
        let root = init_repository(folder.path(), "repo").await;
        std::fs::write(root.join("kept.txt"), "one\n").expect("written");
        std::fs::write(root.join("gone.txt"), "gone\n").expect("written");
        std::fs::write(root.join("old_name.txt"), "a\nb\nc\nd\n").expect("written");
        git(&root, &["add", "."]).await;
        git(&root, &["commit", "-q", "-m", "Files"]).await;
        git(&root, &["checkout", "-q", "-b", "feature"]).await;

        std::fs::write(root.join("committed.txt"), "new\n").expect("written");
        git(&root, &["add", "committed.txt"]).await;
        git(&root, &["commit", "-q", "-m", "On the branch"]).await;
        git(&root, &["checkout", "-q", "main"]).await;
        std::fs::write(root.join("on_main.txt"), "main\n").expect("written");
        git(&root, &["add", "on_main.txt"]).await;
        git(&root, &["commit", "-q", "-m", "Main moved on"]).await;
        git(&root, &["checkout", "-q", "feature"]).await;

        git(&root, &["mv", "old_name.txt", "new_name.txt"]).await;
        git(&root, &["rm", "-q", "gone.txt"]).await;
        std::fs::write(root.join("kept.txt"), "two\n").expect("unstaged");
        std::fs::write(root.join("untracked.txt"), "hi\n").expect("untracked");

        let base = merge_base(&root, "main").await.expect("a merge base");
        let paths = changed_paths(&root, &base).await.expect("listed");

        assert_eq!(
            statuses(&paths),
            [
                ("committed.txt", ChangedPathStatus::Added),
                ("gone.txt", ChangedPathStatus::Removed),
                ("kept.txt", ChangedPathStatus::Modified),
                ("new_name.txt", ChangedPathStatus::Renamed),
                ("untracked.txt", ChangedPathStatus::Added),
            ],
            "main's own commit is not a change of the branch"
        );
        assert_eq!(paths[3].previous_path.as_deref(), Some("old_name.txt"));

        assert_eq!(
            file_at_commit(&root, &base, "kept.txt").await,
            Ok(FileContents::Text("one\n".to_string()))
        );
        assert_eq!(
            file_in_working_tree(&root, "kept.txt").await,
            Ok(FileContents::Text("two\n".to_string()))
        );
    }

    #[tokio::test]
    async fn git_diffs_refuse_a_missing_base_and_read_binary_files_as_binary() {
        let folder = tempfile::tempdir().expect("a folder");
        let root = init_repository(folder.path(), "repo").await;

        assert_eq!(
            merge_base(&root, "nowhere").await,
            Err(GitDiffError::BaseMissing("nowhere".to_string()))
        );
        assert_eq!(
            merge_base(&root, "--all").await,
            Err(GitDiffError::BaseMissing("--all".to_string()))
        );

        std::fs::write(root.join("image.bin"), [1, 0, 2]).expect("written");
        assert_eq!(
            file_in_working_tree(&root, "image.bin").await,
            Ok(FileContents::Binary)
        );
    }
}
