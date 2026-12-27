//! A plan's files, read line by line: `plan.md` and the files its `→`
//! links open, in the plan's folder of the project's artifacts directory.
//! A page shows each line on its own, so a person can ask about it. Read
//! on the server's disk; a device asks the server. See
//! `docs/suggestions/arc-plans.md`.

use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::artifacts::{self, ArtifactError};
use crate::app::plans::{self, PlanError};
use crate::app::projects;
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::markdown_html;
use crate::sync::online_reads;

/// The largest file `get` reads.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// How a page's link names a file of the plan, in the HTML of a line.
pub const PLAN_FILE_LINK_PREFIX: &str = "#plan-file:";
/// How a page's link names another file of the artifacts directory.
pub const ARTIFACT_LINK_PREFIX: &str = "#plan-artifact:";

/// What a line of a plan's file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanLineKind {
    /// `## Name`, at `level`.
    Heading,
    /// A `**Name**` line alone: a group of the lines after it.
    Group,
    /// A `- ` or `1. ` line. `- [ ]` makes it open.
    Item,
    /// A `> ` line.
    Quote,
    /// Any other line of text.
    Paragraph,
    /// A fenced block, all its lines.
    Code,
    /// A table, all its lines.
    Table,
    /// `---` alone.
    Rule,
}

/// A line of a plan's file, or a block of lines (a code block, a table).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanLine {
    /// The line's number in the file, from 1; a block's first line.
    pub number: usize,
    pub kind: PlanLineKind,
    /// A heading's level, 2 to 6; 0 for the other kinds.
    pub level: u8,
    /// An item's depth in its list, from 0.
    pub indent: usize,
    /// A numbered item's number, such as `1.`.
    pub marker: Option<String>,
    /// Whether the item has an unchecked box: not agreed yet.
    pub open: bool,
    /// The line as the file has it.
    pub text: String,
    /// The line's words as HTML, without its marker, box and `→` link.
    /// Raw HTML is left out. A link to a file of the plan reads
    /// `#plan-file:<path>`, and to another artifact `#plan-artifact:<path>`.
    pub html: String,
    /// Where the line's `→` leads: a path from the plan's folder.
    pub link: Option<String>,
}

/// A file of a plan, as lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanFile {
    /// From the plan's folder, with `/` between folders.
    pub path: String,
    /// The file's `# ` line, which isn't among its lines.
    pub title: Option<String>,
    pub lines: Vec<PlanLine>,
    pub modified_at: DateTime<Utc>,
}

/// A file of the project's plan `plan`, by its path from the plan's folder.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    plan: &str,
    path: &str,
) -> Result<PlanFile, PlanError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!(
            "/api/projects/{project_id}/plans/{}/files/{}",
            artifacts::encoded_segments(plan),
            artifacts::encoded_segments(path)
        );
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let directory = plans::directory_of(deployment, user, project_id, plan).await?;
    let (plan, path) = (plan.to_string(), path.to_string());
    tokio::task::spawn_blocking(move || read_in(&directory, &plan, &path))
        .await
        .map_err(|error| PlanError::Read(error.to_string()))?
}

/// The file at `path` in the plan's folder `directory`, read as lines.
pub(crate) fn read_in(directory: &Path, plan: &str, path: &str) -> Result<PlanFile, PlanError> {
    let file = artifacts::file_in(directory, path).map_err(|error| match error {
        ArtifactError::PathRefused { path } => PlanError::PathRefused { path },
        _ => PlanError::NotFound {
            path: path.to_string(),
        },
    })?;
    let metadata = std::fs::metadata(&file).map_err(|error| PlanError::Read(error.to_string()))?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err(PlanError::TooLarge {
            path: path.to_string(),
        });
    }
    let text = std::fs::read_to_string(&file).map_err(|_| PlanError::NotText {
        path: path.to_string(),
    })?;
    let (title, lines) = lines_of(&text, plan, path);
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    Ok(PlanFile {
        path: path.to_string(),
        title,
        lines,
        modified_at: DateTime::<Utc>::from(modified),
    })
}

/// The file's `# ` title, and its other lines, each line parsed on its
/// own. Blank lines are left out.
pub(crate) fn lines_of(text: &str, plan: &str, path: &str) -> (Option<String>, Vec<PlanLine>) {
    let source: Vec<&str> = text.lines().collect();
    let mut title = None;
    let mut lines = Vec::new();
    let mut index = 0;
    while index < source.len() {
        let raw = source[index];
        let number = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            index += 1;
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let fence = &trimmed[..3];
            let mut end = index + 1;
            while end < source.len() && !source[end].trim().starts_with(fence) {
                end += 1;
            }
            let last = end.min(source.len() - 1);
            lines.push(block(
                PlanLineKind::Code,
                number,
                &source[index..=last],
                plan,
                path,
            ));
            index = last + 1;
            continue;
        }
        if trimmed.starts_with('|') {
            let mut end = index;
            while end + 1 < source.len() && source[end + 1].trim().starts_with('|') {
                end += 1;
            }
            lines.push(block(
                PlanLineKind::Table,
                number,
                &source[index..=end],
                plan,
                path,
            ));
            index = end + 1;
            continue;
        }
        if title.is_none()
            && lines.is_empty()
            && let Some(words) = trimmed.strip_prefix("# ")
        {
            title = Some(without_link(words).0.trim().to_string());
            index += 1;
            continue;
        }
        lines.push(line_of(raw, number, plan, path));
        index += 1;
    }
    (title, lines)
}

/// A single line, by what it starts with.
fn line_of(raw: &str, number: usize, plan: &str, path: &str) -> PlanLine {
    let trimmed = raw.trim();
    let mut line = PlanLine {
        number,
        kind: PlanLineKind::Paragraph,
        level: 0,
        indent: 0,
        marker: None,
        open: false,
        text: raw.to_string(),
        html: String::new(),
        link: None,
    };
    let mut words = trimmed;
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        line.kind = PlanLineKind::Heading;
        line.level = u8::try_from(hashes.max(2)).unwrap_or(2);
        words = trimmed[hashes..].trim_start();
    } else if matches!(trimmed, "---" | "***" | "___") {
        line.kind = PlanLineKind::Rule;
        return line;
    } else if let Some(rest) = trimmed.strip_prefix('>') {
        line.kind = PlanLineKind::Quote;
        words = rest.trim_start();
    } else if let Some((marker, rest)) = item_marker(trimmed) {
        line.kind = PlanLineKind::Item;
        line.indent = indent_of(raw);
        line.marker = marker;
        words = rest;
        if let Some(rest) = words.strip_prefix("[ ] ") {
            line.open = true;
            words = rest;
        } else if let Some(rest) = words
            .strip_prefix("[x] ")
            .or_else(|| words.strip_prefix("[X] "))
        {
            words = rest;
        }
    } else if is_group(trimmed) {
        line.kind = PlanLineKind::Group;
        words = &trimmed[2..trimmed.len() - 2];
    }
    let (words, link) = without_link(words);
    line.link = link.and_then(|link| resolved(path, link));
    line.html = inline_html(words.trim_end(), plan, path);
    line
}

/// A block of lines shown as one: a code block or a table.
fn block(kind: PlanLineKind, number: usize, source: &[&str], plan: &str, path: &str) -> PlanLine {
    let text = source.join("\n");
    PlanLine {
        number,
        kind,
        level: 0,
        indent: 0,
        marker: None,
        open: false,
        html: markdown_html::render_markdown_html_with_links(&text, link_rewriter(plan, path)),
        text,
        link: None,
    }
}

/// An item's number (none for `- `, `* ` and `+ `) and the words after its
/// marker, or none when the line isn't an item.
fn item_marker(trimmed: &str) -> Option<(Option<String>, &str)> {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(bullet) {
            return Some((None, rest));
        }
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    let rest = &trimmed[digits..];
    if digits > 0 && (rest.starts_with(". ") || rest.starts_with(") ")) {
        return Some((Some(trimmed[..=digits].to_string()), &rest[2..]));
    }
    None
}

/// A `**Name**` line alone, with no other bold in it.
fn is_group(trimmed: &str) -> bool {
    trimmed.len() > 4
        && trimmed.starts_with("**")
        && trimmed.ends_with("**")
        && !trimmed[2..trimmed.len() - 2].contains("**")
}

/// An item's depth: two spaces, or a tab, a level.
fn indent_of(raw: &str) -> usize {
    let spaces: usize = raw
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum();
    spaces / 2
}

/// The words without a `[→](path)` at their end, and that path.
fn without_link(words: &str) -> (&str, Option<&str>) {
    let end = words.trim_end().trim_end_matches('.').trim_end();
    let Some(open) = end.rfind("[→](") else {
        return (words, None);
    };
    if !end.ends_with(')') {
        return (words, None);
    }
    let target = &end[open + "[→](".len()..end.len() - 1];
    if target.is_empty() || target.contains(')') {
        return (words, None);
    }
    (&words[..open], Some(target))
}

/// The words as HTML, without the paragraph around them.
fn inline_html(words: &str, plan: &str, path: &str) -> String {
    let html = markdown_html::render_markdown_html_with_links(words, link_rewriter(plan, path));
    let html = html.trim_end();
    match html
        .strip_prefix("<p>")
        .and_then(|inner| inner.strip_suffix("</p>"))
    {
        Some(inner) if !inner.contains("<p>") => inner.to_string(),
        _ => html.to_string(),
    }
}

/// What a link in the file at `path` becomes in its HTML: a file of the
/// plan, another artifact, or itself when it leads elsewhere.
fn link_rewriter(plan: &str, path: &str) -> impl Fn(&str) -> String + Send + Sync + 'static {
    let (plan, path) = (plan.to_string(), path.to_string());
    move |href: &str| match resolved(&path, href) {
        Some(target) if target.ends_with(".md") => format!("{PLAN_FILE_LINK_PREFIX}{target}"),
        Some(target) => format!("{ARTIFACT_LINK_PREFIX}plans/{plan}/{target}"),
        None => href.to_string(),
    }
}

/// A link's path from the plan's folder, as the file at `from` gives it:
/// none for an address elsewhere, an anchor, or a path out of the folder.
pub(crate) fn resolved(from: &str, href: &str) -> Option<String> {
    let href = href.split(['#', '?']).next().unwrap_or_default();
    if href.is_empty() || href.contains("://") || href.contains(':') || href.starts_with('/') {
        return None;
    }
    let mut parts: Vec<String> = Path::new(from)
        .parent()
        .map(|folder| {
            folder
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for component in PathBuf::from(href).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: &str = "# Plans in Arc

## Overview [→](overview/00.md)

> A short summary. [→](overview/01.md)

## Questions [→](questions/00.md)

**Product**
A statement, settled [→](requirements/01.md)
- The plan is a document first [→](questions/01.md)
- [ ] What does a section's **00.md** hold? [→](questions/03.md)
  - [x] A nested one, checked
1. A numbered one

**Option 1** The document with agents in the margin [→](options/01.md).
";

    #[test]
    fn plans_files_lines_of_reads_each_kind_of_line() {
        let (title, lines) = lines_of(PLAN, "plans-in-arc", "plan.md");

        assert_eq!(title.as_deref(), Some("Plans in Arc"));
        let kinds: Vec<_> = lines.iter().map(|line| line.kind).collect();
        use PlanLineKind::*;
        assert_eq!(
            kinds,
            [
                Heading, Quote, Heading, Group, Paragraph, Item, Item, Item, Item, Paragraph
            ]
        );
        assert_eq!(lines[0].level, 2);
        assert_eq!(lines[0].html, "Overview");
        assert_eq!(lines[0].link.as_deref(), Some("overview/00.md"));
        assert_eq!(lines[0].number, 3);
        assert_eq!(lines[3].html, "Product");
        let open = &lines[6];
        assert!(open.open);
        assert_eq!(
            open.html,
            "What does a section's <strong>00.md</strong> hold?"
        );
        assert_eq!(open.link.as_deref(), Some("questions/03.md"));
        assert!(!lines[5].open);
        assert!(!lines[7].open && lines[7].indent == 1 && lines[7].html == "A nested one, checked");
        assert_eq!(lines[8].marker.as_deref(), Some("1."));
        assert_eq!(
            lines[9].html,
            "<strong>Option 1</strong> The document with agents in the margin"
        );
        assert_eq!(lines[9].link.as_deref(), Some("options/01.md"));
    }

    #[test]
    fn plans_files_lines_of_keeps_code_blocks_and_tables_whole() {
        let text = "# A file\n\nBefore\n```rust\nfn main() {}\n\n```\n| a | b |\n|---|---|\n| 1 | 2 |\nAfter";
        let (_, lines) = lines_of(text, "p", "questions/01.md");

        let kinds: Vec<_> = lines.iter().map(|line| line.kind).collect();
        use PlanLineKind::*;
        assert_eq!(kinds, [Paragraph, Code, Table, Paragraph]);
        assert_eq!(lines[1].number, 4);
        assert!(lines[1].html.contains("fn main()"), "{}", lines[1].html);
        assert!(lines[2].html.contains("<table>"), "{}", lines[2].html);
        assert_eq!(lines[3].number, 11);
    }

    #[test]
    fn plans_files_links_open_as_files_of_the_plan() {
        let (_, lines) = lines_of(
            "See [the list](00.md), [a shot](01.md.screenshot.png), [up](../plan.md) and [the web](https://example.com).",
            "plans-in-arc",
            "questions/02.md",
        );

        let html = &lines[0].html;
        assert!(
            html.contains("href=\"#plan-file:questions/00.md\""),
            "{html}"
        );
        assert!(
            html.contains(
                "href=\"#plan-artifact:plans/plans-in-arc/questions/01.md.screenshot.png\""
            ),
            "{html}"
        );
        assert!(html.contains("href=\"#plan-file:plan.md\""), "{html}");
        assert!(html.contains("href=\"https://example.com\""), "{html}");
    }

    #[test]
    fn plans_files_resolved_stays_in_the_plan() {
        assert_eq!(
            resolved("plan.md", "questions/03.md").as_deref(),
            Some("questions/03.md")
        );
        assert_eq!(
            resolved("questions/00.md", "03.md#answer").as_deref(),
            Some("questions/03.md")
        );
        assert_eq!(
            resolved("questions/00.md", "./03.md").as_deref(),
            Some("questions/03.md")
        );
        for elsewhere in [
            "../../secret.md",
            "/etc/hosts",
            "https://example.com",
            "mailto:a@b.c",
            "#top",
            "",
        ] {
            assert_eq!(resolved("questions/00.md", elsewhere), None, "{elsewhere}");
        }
    }

    #[test]
    fn plans_files_read_in_reads_a_file_and_refuses_paths_out_of_the_plan() {
        let folder = tempfile::tempdir().expect("a folder");
        let directory = folder.path().join("plans-in-arc");
        std::fs::create_dir_all(directory.join("questions")).expect("folders");
        std::fs::write(
            directory.join("questions/03.md"),
            "# What 00.md holds\n\n## Options\n1. The full list",
        )
        .expect("written");
        std::fs::write(folder.path().join("secret.md"), "secret").expect("written");

        let file = read_in(&directory, "plans-in-arc", "questions/03.md").expect("read");
        assert_eq!(file.title.as_deref(), Some("What 00.md holds"));
        assert_eq!(file.lines.len(), 2);
        assert!(matches!(
            read_in(&directory, "plans-in-arc", "../secret.md"),
            Err(PlanError::PathRefused { .. })
        ));
        assert!(matches!(
            read_in(&directory, "plans-in-arc", "questions/04.md"),
            Err(PlanError::NotFound { .. })
        ));
    }
}
