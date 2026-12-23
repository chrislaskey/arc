//! Where each review comment's line is now, as the code changed since it
//! was written, see "When the code changes" in
//! `docs/suggestions/arc-code-reviews.md`. Found on the server, in the
//! working tree, by the text the comment kept of its first line: the
//! same line when it still has that text; else the nearest line with
//! it, moved; else a similar line within a few lines, changed; else the
//! line is gone, and the comment stays near where it was.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::data::app_reviews_comments::ReviewComment;
use crate::services::git_diffs::{self, FileContents};

/// How far a changed line may be from where it was.
const CHANGED_LINE_REACH: i32 = 4;
/// How alike a changed line's words must be to the old ones, from 0 to 1.
const CHANGED_LINE_LIKENESS: f64 = 0.35;

/// What happened to a comment's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewCommentPlaceState {
    /// The line is where it was, as it was.
    Same,
    /// The line is as it was, at another number.
    Moved,
    /// A line like it is near where it was: the code changed.
    Changed,
    /// No line like it is left.
    Removed,
}

/// Where a comment goes now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewCommentPlace {
    pub comment_id: Uuid,
    pub state: ReviewCommentPlaceState,
    /// Its first and last lines now; for a removed line, the line before
    /// where it was.
    pub line: i32,
    pub end_line: i32,
    /// The text of `line` now, for a changed line; else the kept text.
    pub line_text: String,
}

/// Each comment's place in the working tree in `worktree`, the files read
/// once each.
pub(crate) async fn list_in(
    worktree: &Path,
    comments: &[ReviewComment],
) -> Vec<ReviewCommentPlace> {
    let paths: HashSet<&str> = comments
        .iter()
        .map(|comment| comment.path.as_str())
        .collect();
    let mut texts: HashMap<&str, Option<String>> = HashMap::new();
    for path in paths {
        let text = match git_diffs::file_in_working_tree(worktree, path).await {
            Ok(FileContents::Text(text)) => Some(text),
            _ => None,
        };
        texts.insert(path, text);
    }
    comments
        .iter()
        .map(|comment| {
            let text = texts
                .get(comment.path.as_str())
                .cloned()
                .flatten()
                .unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            place_in(&lines, comment)
        })
        .collect()
}

/// The comment's place among the file's lines.
pub(crate) fn place_in(lines: &[&str], comment: &ReviewComment) -> ReviewCommentPlace {
    let span = comment.end_line - comment.line;
    let placed = |state, line: i32, line_text: &str| ReviewCommentPlace {
        comment_id: comment.id,
        state,
        line,
        end_line: line + span,
        line_text: line_text.to_string(),
    };
    let text_at = |line: i32| {
        usize::try_from(line - 1)
            .ok()
            .and_then(|index| lines.get(index))
            .copied()
    };
    if text_at(comment.line) == Some(comment.line_text.as_str()) {
        return placed(
            ReviewCommentPlaceState::Same,
            comment.line,
            &comment.line_text,
        );
    }
    let numbered = || (1..).zip(lines.iter().copied());
    let nearest_same = numbered()
        .filter(|(_, text)| *text == comment.line_text)
        .min_by_key(|(line, _)| (line - comment.line).abs());
    if let Some((line, _)) = nearest_same {
        return placed(ReviewCommentPlaceState::Moved, line, &comment.line_text);
    }
    let most_alike = numbered()
        .filter(|(line, _)| (line - comment.line).abs() <= CHANGED_LINE_REACH)
        .map(|(line, text)| (line, text, likeness(text, &comment.line_text)))
        .filter(|(_, _, alike)| *alike >= CHANGED_LINE_LIKENESS)
        .max_by(|a, b| a.2.total_cmp(&b.2).then_with(|| b.0.cmp(&a.0)));
    if let Some((line, text, _)) = most_alike {
        return placed(ReviewCommentPlaceState::Changed, line, text);
    }
    let before = comment
        .line
        .saturating_sub(1)
        .min(i32::try_from(lines.len()).unwrap_or(i32::MAX))
        .max(1);
    ReviewCommentPlace {
        comment_id: comment.id,
        state: ReviewCommentPlaceState::Removed,
        line: before,
        end_line: before,
        line_text: comment.line_text.clone(),
    }
}

/// How many of two lines' words they share, of all their words: 1 for
/// the same words, 0 for none in common.
fn likeness(a: &str, b: &str) -> f64 {
    let words = |text: &str| -> HashSet<String> {
        text.split(|character: char| !character.is_alphanumeric() && character != '_')
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (a, b) = (words(a), words(b));
    let all = a.union(&b).count();
    if all == 0 {
        return 0.0;
    }
    let shared = a.intersection(&b).count();
    shared as f64 / all as f64
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn comment_on(line: i32, line_text: &str) -> ReviewComment {
        let now = Utc::now();
        ReviewComment {
            id: Uuid::now_v7(),
            review_id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            path: "src/prompts.rs".to_string(),
            line,
            end_line: line + 1,
            line_text: line_text.to_string(),
            commit_sha: "a367a9e".to_string(),
            body: "Hm?".to_string(),
            resolved_at: None,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    const BEFORE: &[&str] = &[
        "use crate::services::terminals;",
        "pub async fn create() {",
        "    let session = agent.session()?;",
        "    let text = prompt.replace('\\r', \"\");",
        "    tokio::time::sleep(PASTE_SETTLE).await;",
        "    terminals::send_enter(session).await?;",
        "}",
    ];

    #[test]
    fn reviews_places_follow_a_line_moved_changed_or_removed() {
        let after = [
            "use crate::services::terminals;",
            "use std::time::Duration;",
            "pub async fn create() {",
            "    let session = agent.session()?;",
            "    let text = prompt.replace(\"\\r\\n\", \"\\n\").replace('\\r', \"\\n\");",
            "    terminals::send_enter_when_idle(session, PASTE_SETTLE).await?;",
            "}",
        ];
        let same = place_in(BEFORE, &comment_on(3, BEFORE[2]));
        assert_eq!(
            (same.state, same.line, same.end_line),
            (ReviewCommentPlaceState::Same, 3, 4)
        );

        let moved = place_in(&after, &comment_on(3, BEFORE[2]));
        assert_eq!(
            (moved.state, moved.line, moved.end_line),
            (ReviewCommentPlaceState::Moved, 4, 5)
        );

        let changed = place_in(&after, &comment_on(4, BEFORE[3]));
        assert_eq!(
            (changed.state, changed.line),
            (ReviewCommentPlaceState::Changed, 5)
        );
        assert_eq!(changed.line_text, after[4]);

        let removed = place_in(&after, &comment_on(5, BEFORE[4]));
        assert_eq!(
            (removed.state, removed.line),
            (ReviewCommentPlaceState::Removed, 4)
        );
        assert_eq!(removed.line_text, BEFORE[4]);

        let empty = place_in(&[], &comment_on(5, BEFORE[4]));
        assert_eq!(
            (empty.state, empty.line),
            (ReviewCommentPlaceState::Removed, 1)
        );
    }
}
