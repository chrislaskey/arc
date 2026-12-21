//! A project's code changes: what its worktree changed since the branch
//! left its base branch, file by file, as the Code page shows them. See
//! `docs/suggestions/arc-code.md`. Read on the server's disk and never
//! stored; a device asks the server.
//!
//! Each file shows its changed lines with a few lines around them, and
//! the whole of a function a change falls in, where its language's
//! functions can be found.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};
use thiserror::Error;
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::git_diffs::{
    self, ChangedPath, ChangedPathStatus, FileContents, GitDiffError,
};
use crate::sync::online_reads::{self, OnlineReadError};

/// Unchanged lines kept around each change.
const CONTEXT_LINE_COUNT: usize = 3;
/// A file shows at most this many lines: a lock file should not freeze
/// the page.
pub const MAX_FILE_LINES: usize = 2000;
/// How long one file's diff may take before it settles for a rougher one.
const DIFF_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Error)]
pub enum CodeChangesError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Git(#[from] GitDiffError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error("the changes could not be compared: {0}")]
    Compare(String),
}

/// The changes of a project's worktree against its base branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeChanges {
    pub base_branch: String,
    /// Where the branch left the base branch, the commit compared from.
    pub base_commit: String,
    /// Sorted by path.
    pub files: Vec<FileChange>,
}

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeStatus {
    Added,
    Modified,
    Removed,
    Renamed,
}

/// One changed file and the lines it shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    /// The path now, or in the base when removed.
    pub path: String,
    /// The path in the base. Only set when renamed.
    pub previous_path: Option<String>,
    pub status: FileChangeStatus,
    /// A binary file shows no lines, nor does one that couldn't be read.
    pub is_binary: bool,
    pub added_line_count: usize,
    pub removed_line_count: usize,
    /// The lines shown, in order. A jump in the line numbers is a gap.
    pub lines: Vec<DiffLine>,
    /// Lines left out after `MAX_FILE_LINES`.
    pub omitted_line_count: usize,
}

/// How a line differs between the base and now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

/// One line of a file's diff. Context lines have both numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    /// The line in the base. None for an added line.
    pub old_number: Option<usize>,
    /// The line now. None for a removed line.
    pub new_number: Option<usize>,
    pub text: String,
}

/// The project's changes against its base branch.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<CodeChanges, CodeChangesError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/code_changes");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    list_in(Path::new(&project.worktree_path), &project.base_branch).await
}

/// The changes of the worktree in `directory` against `base_branch`.
pub(crate) async fn list_in(
    directory: &Path,
    base_branch: &str,
) -> Result<CodeChanges, CodeChangesError> {
    let base_commit = git_diffs::merge_base(directory, base_branch).await?;
    let mut files = Vec::new();
    for changed in git_diffs::changed_paths(directory, &base_commit).await? {
        files.push(file_change(directory, &base_commit, changed).await?);
    }
    Ok(CodeChanges {
        base_branch: base_branch.to_string(),
        base_commit,
        files,
    })
}

/// One file's change: both versions read, then compared in a blocking
/// task, as a long file takes a while.
async fn file_change(
    directory: &Path,
    base_commit: &str,
    changed: ChangedPath,
) -> Result<FileChange, CodeChangesError> {
    let old_path = match changed.status {
        ChangedPathStatus::Added => None,
        ChangedPathStatus::Renamed => changed.previous_path.clone(),
        ChangedPathStatus::Modified | ChangedPathStatus::Removed => Some(changed.path.clone()),
    };
    let old = match &old_path {
        Some(path) => git_diffs::file_at_commit(directory, base_commit, path).await,
        None => Ok(FileContents::Text(String::new())),
    };
    let new = match changed.status {
        ChangedPathStatus::Removed => Ok(FileContents::Text(String::new())),
        _ => git_diffs::file_in_working_tree(directory, &changed.path).await,
    };
    // A file that can't be read, such as a submodule, shows no lines
    // rather than failing the page.
    let readable = |read: Result<FileContents, GitDiffError>| {
        read.unwrap_or_else(|error| {
            tracing::warn!("{} is shown without its lines: {error}", changed.path);
            FileContents::Binary
        })
    };
    let (old, new) = (readable(old), readable(new));
    let status = match changed.status {
        ChangedPathStatus::Added => FileChangeStatus::Added,
        ChangedPathStatus::Modified => FileChangeStatus::Modified,
        ChangedPathStatus::Removed => FileChangeStatus::Removed,
        ChangedPathStatus::Renamed => FileChangeStatus::Renamed,
    };
    let (FileContents::Text(old), FileContents::Text(new)) = (old, new) else {
        return Ok(FileChange {
            path: changed.path,
            previous_path: changed.previous_path,
            status,
            is_binary: true,
            added_line_count: 0,
            removed_line_count: 0,
            lines: Vec::new(),
            omitted_line_count: 0,
        });
    };
    let compared = tokio::task::spawn_blocking(move || file_lines(&old, &new))
        .await
        .map_err(|error| CodeChangesError::Compare(error.to_string()))?;
    Ok(FileChange {
        path: changed.path,
        previous_path: changed.previous_path,
        status,
        is_binary: false,
        added_line_count: compared.added_line_count,
        removed_line_count: compared.removed_line_count,
        lines: compared.lines,
        omitted_line_count: compared.omitted_line_count,
    })
}

/// The lines a file shows, and its counts.
#[derive(Debug, PartialEq, Eq)]
struct FileLines {
    added_line_count: usize,
    removed_line_count: usize,
    lines: Vec<DiffLine>,
    omitted_line_count: usize,
}

/// Compares two versions of a file: every changed line, with
/// `CONTEXT_LINE_COUNT` lines around it.
fn file_lines(old: &str, new: &str) -> FileLines {
    let all = every_line(old, new);
    let added_line_count = count_of(&all, DiffLineKind::Added);
    let removed_line_count = count_of(&all, DiffLineKind::Removed);
    let mut lines = shown_lines(all);
    let omitted_line_count = lines.len().saturating_sub(MAX_FILE_LINES);
    lines.truncate(MAX_FILE_LINES);
    FileLines {
        added_line_count,
        removed_line_count,
        lines,
        omitted_line_count,
    }
}

/// Both versions as one sequence of lines, each marked unchanged, added
/// or removed.
fn every_line(old: &str, new: &str) -> Vec<DiffLine> {
    TextDiff::configure()
        .timeout(DIFF_TIMEOUT)
        .diff_lines(old, new)
        .iter_all_changes()
        .map(|change| DiffLine {
            kind: match change.tag() {
                ChangeTag::Equal => DiffLineKind::Context,
                ChangeTag::Delete => DiffLineKind::Removed,
                ChangeTag::Insert => DiffLineKind::Added,
            },
            old_number: change.old_index().map(|index| index + 1),
            new_number: change.new_index().map(|index| index + 1),
            text: change.value().trim_end_matches(['\n', '\r']).to_string(),
        })
        .collect()
}

fn count_of(lines: &[DiffLine], kind: DiffLineKind) -> usize {
    lines.iter().filter(|line| line.kind == kind).count()
}

/// The changed lines and the unchanged ones near them.
fn shown_lines(all: Vec<DiffLine>) -> Vec<DiffLine> {
    let mut shown = vec![false; all.len()];
    for (index, line) in all.iter().enumerate() {
        if line.kind == DiffLineKind::Context {
            continue;
        }
        let first = index.saturating_sub(CONTEXT_LINE_COUNT);
        let last = (index + CONTEXT_LINE_COUNT).min(all.len() - 1);
        shown[first..=last].fill(true);
    }
    all.into_iter()
        .zip(shown)
        .filter_map(|(line, shown)| shown.then_some(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::git_diffs::tests::git;
    use crate::services::git_worktrees::tests::init_repository;

    fn marks(lines: &[DiffLine]) -> Vec<(char, Option<usize>, Option<usize>)> {
        lines
            .iter()
            .map(|line| {
                let mark = match line.kind {
                    DiffLineKind::Context => ' ',
                    DiffLineKind::Added => '+',
                    DiffLineKind::Removed => '-',
                };
                (mark, line.old_number, line.new_number)
            })
            .collect()
    }

    fn numbered(count: usize) -> String {
        (1..=count)
            .map(|number| format!("line {number}\n"))
            .collect()
    }

    #[test]
    fn code_changes_show_a_change_with_three_lines_around_it() {
        let old = numbered(20);
        let new = old.replace("line 10\n", "changed\n");

        let compared = file_lines(&old, &new);

        assert_eq!(compared.lines.len(), 8, "3 before, -, +, 3 after");
        assert_eq!(compared.lines[0].text, "line 7");
        assert_eq!(compared.lines[3].kind, DiffLineKind::Removed);
        assert_eq!(compared.lines[4].text, "changed");
        assert_eq!(compared.lines[7].text, "line 13");
        assert_eq!(
            (compared.added_line_count, compared.removed_line_count),
            (1, 1)
        );
    }

    #[test]
    fn code_changes_show_far_apart_changes_with_a_gap_between() {
        let old = numbered(30);
        let new = old
            .replace("line 5\n", "five\n")
            .replace("line 25\n", "twenty-five\n");

        let lines = file_lines(&old, &new).lines;

        let numbers: Vec<_> = lines.iter().filter_map(|line| line.new_number).collect();
        assert_eq!(numbers, [2, 3, 4, 5, 6, 7, 8, 22, 23, 24, 25, 26, 27, 28]);
    }

    #[test]
    fn code_changes_show_an_added_file_whole_and_a_removed_one_whole() {
        assert_eq!(
            marks(&file_lines("", "one\ntwo\n").lines),
            [('+', None, Some(1)), ('+', None, Some(2))]
        );
        assert_eq!(
            marks(&file_lines("one\n", "").lines),
            [('-', Some(1), None)]
        );
        assert!(file_lines("same\n", "same\n").lines.is_empty());
    }

    #[test]
    fn code_changes_show_at_most_the_maximum_and_count_the_rest() {
        let compared = file_lines("", &numbered(MAX_FILE_LINES + 5));

        assert_eq!(compared.lines.len(), MAX_FILE_LINES);
        assert_eq!(compared.omitted_line_count, 5);
        assert_eq!(compared.added_line_count, MAX_FILE_LINES + 5);
    }

    #[tokio::test]
    async fn code_changes_list_the_worktree_against_its_base_branch() {
        let folder = tempfile::tempdir().expect("a folder");
        let root = init_repository(folder.path(), "repo").await;
        std::fs::write(root.join("notes.txt"), "one\ntwo\n").expect("written");
        std::fs::write(root.join("old.txt"), "a\nb\nc\nd\ne\n").expect("written");
        git(&root, &["add", "."]).await;
        git(&root, &["commit", "-q", "-m", "Files"]).await;
        git(&root, &["checkout", "-q", "-b", "feature"]).await;
        std::fs::write(root.join("notes.txt"), "one\n2\n").expect("changed");
        git(&root, &["mv", "old.txt", "new.txt"]).await;
        std::fs::write(root.join("image.bin"), [0, 1, 2]).expect("written");

        let changes = list_in(&root, "main").await.expect("listed");

        assert_eq!(changes.base_branch, "main");
        let summary: Vec<_> = changes
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.status, file.is_binary))
            .collect();
        assert_eq!(
            summary,
            [
                ("image.bin", FileChangeStatus::Added, true),
                ("new.txt", FileChangeStatus::Renamed, false),
                ("notes.txt", FileChangeStatus::Modified, false),
            ]
        );
        assert!(changes.files[1].lines.is_empty(), "moved, not changed");
        assert_eq!(changes.files[1].previous_path.as_deref(), Some("old.txt"));
        assert_eq!(
            marks(&changes.files[2].lines),
            [
                (' ', Some(1), Some(1)),
                ('-', Some(2), None),
                ('+', None, Some(2)),
            ]
        );
    }
}
