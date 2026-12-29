//! A project's code changes: what its worktree changed since the branch
//! left its base branch, file by file, as the Code page shows them. See
//! `docs/suggestions/arc-code.md`. Read on the server's disk and never
//! stored; a device asks the server.
//!
//! Each file shows its changed lines with a few lines around them, and
//! the whole of a function a change falls in, where its language's
//! functions can be found.

pub mod function_ranges;

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};
use thiserror::Error;
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::data::app_projects::ProjectStatus;
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::markdown_html;
use crate::services::git_diffs::{
    self, ChangedPath, ChangedPathStatus, FileContents, GitDiffError,
};
use crate::services::git_statuses::{self, GitStatus};
use crate::sync::online_reads::{self, OnlineReadError};
use function_ranges::LineRange;

/// Unchanged lines kept around each change.
const CONTEXT_LINE_COUNT: usize = 3;
/// A file shows at most this many lines: a lock file should not freeze
/// the page.
pub const MAX_FILE_LINES: usize = 2000;
/// A whole file shows at most this many lines.
pub const MAX_WHOLE_FILE_LINES: usize = 10_000;
/// How long one file's diff may take before it settles for a rougher one.
const DIFF_TIMEOUT: Duration = Duration::from_secs(2);
/// The extensions of a Markdown file, which also shows as HTML.
const MARKDOWN_EXTENSIONS: [&str; 3] = ["md", "markdown", "mkd"];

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
    #[error("the project is {0}, so it has no worktree to compare")]
    NotActive(&'static str),
    #[error("{0} is not one of the project's changed files")]
    FileNotChanged(String),
}

/// Which lines of a changed file show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShownLines {
    /// The changed lines, the lines around them and their functions.
    Changes,
    /// Every line of both versions.
    WholeFile,
}

/// The changes of a project's worktree against its base branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeChanges {
    pub base_branch: String,
    /// Where the branch left the base branch, the commit compared from.
    pub base_commit: String,
    /// Sorted by path.
    pub files: Vec<FileChange>,
    /// The worktree's git status, for the Git menu; `None` when git
    /// could not tell.
    pub git: Option<GitStatus>,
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
    /// For a Markdown file, the new version of each stretch of shown
    /// lines as HTML, its added blocks marked `data-added`. Empty for
    /// other files.
    #[serde(default)]
    pub html_hunks: Vec<String>,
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
    if project.status != ProjectStatus::Active {
        return Err(CodeChangesError::NotActive(project.status.as_str()));
    }
    list_in(Path::new(&project.worktree_path), &project.base_branch).await
}

/// One of the project's changed files, with every line of it rather
/// than its changes alone, for the Code page's Whole file.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    path: &str,
) -> Result<FileChange, CodeChangesError> {
    if projects::asks_the_server(deployment).await? {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("path", path)
            .finish();
        let path = format!("/api/projects/{project_id}/code_changes/file?{query}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    if project.status != ProjectStatus::Active {
        return Err(CodeChangesError::NotActive(project.status.as_str()));
    }
    get_in(
        Path::new(&project.worktree_path),
        &project.base_branch,
        path,
    )
    .await
}

/// The whole of the changed file at `path` in the worktree in
/// `directory`, against `base_branch`. Only a path git lists as changed
/// is read.
pub(crate) async fn get_in(
    directory: &Path,
    base_branch: &str,
    path: &str,
) -> Result<FileChange, CodeChangesError> {
    let base_commit = git_diffs::merge_base(directory, base_branch).await?;
    let changed = git_diffs::changed_paths(directory, &base_commit)
        .await?
        .into_iter()
        .find(|changed| changed.path == path)
        .ok_or_else(|| CodeChangesError::FileNotChanged(path.to_string()))?;
    file_change(directory, &base_commit, changed, ShownLines::WholeFile).await
}

/// The changes of the worktree in `directory` against `base_branch`.
pub(crate) async fn list_in(
    directory: &Path,
    base_branch: &str,
) -> Result<CodeChanges, CodeChangesError> {
    let base_commit = git_diffs::merge_base(directory, base_branch).await?;
    let mut files = Vec::new();
    for changed in git_diffs::changed_paths(directory, &base_commit).await? {
        files.push(file_change(directory, &base_commit, changed, ShownLines::Changes).await?);
    }
    Ok(CodeChanges {
        base_branch: base_branch.to_string(),
        base_commit,
        files,
        git: git_statuses::get(directory).await,
    })
}

/// One file's change: both versions read, then compared in a blocking
/// task, as a long file takes a while.
async fn file_change(
    directory: &Path,
    base_commit: &str,
    changed: ChangedPath,
    shown: ShownLines,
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
            html_hunks: Vec::new(),
        });
    };
    let path = changed.path.clone();
    let compared = tokio::task::spawn_blocking(move || match shown {
        ShownLines::Changes => file_lines(&path, &old, &new),
        ShownLines::WholeFile => whole_file_lines(&path, &old, &new),
    })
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
        html_hunks: compared.html_hunks,
    })
}

/// The lines a file shows, and its counts.
#[derive(Debug, PartialEq, Eq)]
struct FileLines {
    added_line_count: usize,
    removed_line_count: usize,
    lines: Vec<DiffLine>,
    omitted_line_count: usize,
    html_hunks: Vec<String>,
}

/// Compares two versions of a file: every changed line, with
/// `CONTEXT_LINE_COUNT` lines around it, and the whole of each function
/// a change falls in, where the path's language has them found.
fn file_lines(path: &str, old: &str, new: &str) -> FileLines {
    let all = every_line(old, new);
    let added_line_count = count_of(&all, DiffLineKind::Added);
    let removed_line_count = count_of(&all, DiffLineKind::Removed);
    let functions = Functions {
        old: function_ranges::list(path, old),
        new: function_ranges::list(path, new),
    };
    let mut lines = shown_lines(all, &functions);
    let omitted_line_count = lines.len().saturating_sub(MAX_FILE_LINES);
    lines.truncate(MAX_FILE_LINES);
    let html_hunks = if is_markdown_path(path) {
        markdown_hunks(&lines)
    } else {
        Vec::new()
    };
    FileLines {
        added_line_count,
        removed_line_count,
        lines,
        omitted_line_count,
        html_hunks,
    }
}

/// Compares two versions of a file and keeps every line of both, up to
/// `MAX_WHOLE_FILE_LINES`.
fn whole_file_lines(path: &str, old: &str, new: &str) -> FileLines {
    let mut lines = every_line(old, new);
    let added_line_count = count_of(&lines, DiffLineKind::Added);
    let removed_line_count = count_of(&lines, DiffLineKind::Removed);
    let omitted_line_count = lines.len().saturating_sub(MAX_WHOLE_FILE_LINES);
    lines.truncate(MAX_WHOLE_FILE_LINES);
    let html_hunks = if is_markdown_path(path) {
        markdown_hunks(&lines)
    } else {
        Vec::new()
    };
    FileLines {
        added_line_count,
        removed_line_count,
        lines,
        omitted_line_count,
        html_hunks,
    }
}

/// True when the path names a Markdown file, by its extension.
fn is_markdown_path(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| {
        MARKDOWN_EXTENSIONS.contains(&extension.to_lowercase().as_str())
    })
}

/// True when lines were left out between the two, by their numbers.
fn has_gap_between(previous: &DiffLine, line: &DiffLine) -> bool {
    let jumped = |before: Option<usize>, after: Option<usize>| matches!((before, after), (Some(before), Some(after)) if after > before + 1);
    jumped(previous.old_number, line.old_number) || jumped(previous.new_number, line.new_number)
}

/// The new version of each stretch of shown lines as HTML, the added
/// blocks marked. Removed lines are left out, and a stretch with no new
/// lines gives no HTML. From Code Reviewer's `render_new_version_hunks`.
fn markdown_hunks(lines: &[DiffLine]) -> Vec<String> {
    let mut hunks: Vec<Vec<&DiffLine>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index == 0 || has_gap_between(&lines[index - 1], line) {
            hunks.push(Vec::new());
        }
        if line.kind != DiffLineKind::Removed
            && let Some(hunk) = hunks.last_mut()
        {
            hunk.push(line);
        }
    }
    hunks
        .iter()
        .filter(|hunk| !hunk.is_empty())
        .map(|hunk| {
            let text: Vec<&str> = hunk.iter().map(|line| line.text.as_str()).collect();
            let added_lines: HashSet<usize> = hunk
                .iter()
                .enumerate()
                .filter(|(_, line)| line.kind == DiffLineKind::Added)
                .map(|(index, _)| index + 1)
                .collect();
            markdown_html::render_markdown_html_marking_added_lines(&text.join("\n"), &added_lines)
        })
        .collect()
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

/// The functions of each version of a file.
struct Functions {
    old: Vec<LineRange>,
    new: Vec<LineRange>,
}

/// The changed lines, the unchanged ones near them, and every line of a
/// function with a change in it.
fn shown_lines(all: Vec<DiffLine>, functions: &Functions) -> Vec<DiffLine> {
    let mut shown = vec![false; all.len()];
    let mut changed_old: Vec<LineRange> = Vec::new();
    let mut changed_new: Vec<LineRange> = Vec::new();
    for (index, line) in all.iter().enumerate() {
        if line.kind == DiffLineKind::Context {
            continue;
        }
        let first = index.saturating_sub(CONTEXT_LINE_COUNT);
        let last = (index + CONTEXT_LINE_COUNT).min(all.len() - 1);
        shown[first..=last].fill(true);
        add_containing(&mut changed_old, &functions.old, line.old_number);
        add_containing(&mut changed_new, &functions.new, line.new_number);
    }
    let in_any = |ranges: &[LineRange], number: Option<usize>| {
        number.is_some_and(|number| ranges.iter().any(|range| range.contains(number)))
    };
    for (line, shown) in all.iter().zip(shown.iter_mut()) {
        if in_any(&changed_old, line.old_number) || in_any(&changed_new, line.new_number) {
            *shown = true;
        }
    }
    all.into_iter()
        .zip(shown)
        .filter_map(|(line, shown)| shown.then_some(line))
        .collect()
}

/// Adds the functions the line is in, once each.
fn add_containing(changed: &mut Vec<LineRange>, functions: &[LineRange], number: Option<usize>) {
    let Some(number) = number else {
        return;
    };
    for range in functions.iter().filter(|range| range.contains(number)) {
        if !changed.contains(range) {
            changed.push(*range);
        }
    }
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

        let compared = file_lines("notes.txt", &old, &new);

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

        let lines = file_lines("notes.txt", &old, &new).lines;

        let numbers: Vec<_> = lines.iter().filter_map(|line| line.new_number).collect();
        assert_eq!(numbers, [2, 3, 4, 5, 6, 7, 8, 22, 23, 24, 25, 26, 27, 28]);
    }

    #[test]
    fn code_changes_show_an_added_file_whole_and_a_removed_one_whole() {
        assert_eq!(
            marks(&file_lines("notes.txt", "", "one\ntwo\n").lines),
            [('+', None, Some(1)), ('+', None, Some(2))]
        );
        assert_eq!(
            marks(&file_lines("notes.txt", "one\n", "").lines),
            [('-', Some(1), None)]
        );
        assert!(file_lines("notes.txt", "same\n", "same\n").lines.is_empty());
    }

    /// A Rust file: `use` lines, then a long function, then a short one.
    fn rust_file(body_line: &str) -> String {
        let mut text = String::new();
        for number in 1..=10 {
            text.push_str(&format!("use crate::item_{number};\n"));
        }
        text.push_str("\n/// Long.\nfn long() {\n");
        for number in 1..=20 {
            let line = if number == 10 {
                body_line.to_string()
            } else {
                format!("let value_{number} = {number};")
            };
            text.push_str(&format!("    {line}\n"));
        }
        text.push_str("}\n\nfn short() {}\n");
        text
    }

    #[test]
    fn code_changes_show_the_whole_function_a_change_is_in() {
        let old = rust_file("let middle = 1;");
        let new = rust_file("let middle = 2;");

        let lines = file_lines("src/lib.rs", &old, &new).lines;

        let first = lines.first().and_then(|line| line.new_number);
        let last = lines.last().and_then(|line| line.new_number);
        assert_eq!(
            (first, last),
            (Some(12), Some(34)),
            "from /// Long. to the closing brace"
        );
        assert_eq!(lines.len(), 24, "23 lines and the removed one");

        let as_text = file_lines("src/lib.txt", &old, &new).lines;
        assert_eq!(as_text.len(), 8, "another language: 3 lines around");
    }

    #[test]
    fn code_changes_show_a_change_outside_functions_with_three_lines_around() {
        let old = rust_file("let middle = 1;");
        let new = old.replace("use crate::item_2;\n", "use crate::other;\n");

        let lines = file_lines("src/lib.rs", &old, &new).lines;

        let numbers: Vec<_> = lines.iter().filter_map(|line| line.new_number).collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn code_changes_show_a_removed_function_whole_from_the_base() {
        let old = "fn kept() {}\n\nfn gone() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    let d = 4;\n    a + b + c + d\n}\n";
        let new = "fn kept() {}\n\nfn gone() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    let d = 4;\n    a + b + c\n}\n";

        let lines = file_lines("src/lib.rs", old, new).lines;

        let old_numbers: Vec<_> = lines.iter().filter_map(|line| line.old_number).collect();
        assert_eq!(old_numbers, [3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn code_changes_show_at_most_the_maximum_and_count_the_rest() {
        let compared = file_lines("notes.txt", "", &numbered(MAX_FILE_LINES + 5));

        assert_eq!(compared.lines.len(), MAX_FILE_LINES);
        assert_eq!(compared.omitted_line_count, 5);
        assert_eq!(compared.added_line_count, MAX_FILE_LINES + 5);
    }

    #[test]
    fn code_changes_show_a_markdown_file_as_html_hunks_with_added_blocks_marked() {
        let old: String = (1..=20).map(|n| format!("line {n}\n\n")).collect();
        let new = old
            .replace("line 2\n", "# changed\n")
            .replace("line 18\n", "later\n");

        let compared = file_lines("docs/Guide.MD", &old, &new);

        assert_eq!(compared.html_hunks.len(), 2);
        assert!(compared.html_hunks[0].contains("<h1 data-added=\"\">changed</h1>"));
        assert!(compared.html_hunks[0].contains("<p>line 1</p>"));
        assert!(!compared.html_hunks[0].contains("line 2<"));
        assert!(compared.html_hunks[1].contains("<p data-added=\"\">later</p>"));
    }

    #[test]
    fn code_changes_show_no_html_for_other_files_or_only_removed_lines() {
        assert!(file_lines("notes.txt", "", "# one\n").html_hunks.is_empty());
        assert!(
            file_lines("notes.md", "one\ntwo\n", "")
                .html_hunks
                .is_empty()
        );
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

    #[tokio::test]
    async fn code_changes_get_a_changed_file_whole_and_refuse_an_unchanged_one() {
        let folder = tempfile::tempdir().expect("a folder");
        let root = init_repository(folder.path(), "repo").await;
        std::fs::write(root.join("notes.txt"), numbered(20)).expect("written");
        std::fs::write(root.join("same.txt"), "same\n").expect("written");
        git(&root, &["add", "."]).await;
        git(&root, &["commit", "-q", "-m", "Files"]).await;
        git(&root, &["checkout", "-q", "-b", "feature"]).await;
        std::fs::write(
            root.join("notes.txt"),
            numbered(20).replace("line 10\n", "ten\n"),
        )
        .expect("changed");

        let file = get_in(&root, "main", "notes.txt").await.expect("got");

        assert_eq!(file.lines.len(), 21, "every line, the removed one too");
        assert_eq!(file.added_line_count, 1);
        assert_eq!(file.removed_line_count, 1);
        let unchanged = get_in(&root, "main", "same.txt").await;
        assert!(matches!(
            unchanged,
            Err(CodeChangesError::FileNotChanged(_))
        ));
        let outside = get_in(&root, "main", "../secret").await;
        assert!(matches!(outside, Err(CodeChangesError::FileNotChanged(_))));
    }
}
