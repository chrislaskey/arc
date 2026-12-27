//! A project's plans: each a folder `plans/<slug>/` in its artifacts
//! directory, with `plan.md` as its entry point. Agents write the files;
//! Arc reads them. `list` gives every plan with its title and how many of
//! its lines are open (`- [ ]`, not agreed yet); `get` gives plan.md as
//! lines, with its open lines by section. Read on the server's disk; a
//! device asks the server. See `docs/suggestions/arc-plans.md`.

use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::app::artifacts;
use crate::app::plans_files::{self, PlanFile, PlanLine, PlanLineKind};
use crate::app::projects::{self, ProjectError};
use crate::app::users::UserError;
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::sync::online_reads::{self, OnlineReadError};

/// The folder of the artifacts directory that holds the plans.
pub const PLANS_FOLDER: &str = "plans";
/// A plan's entry point, in its folder.
pub const PLAN_FILE: &str = "plan.md";
/// The most files of a plan's folder read for its last change.
const MAX_FILES_LOOKED_AT: usize = 2_000;

/// How a plan's files are written, as every agent is told beside the
/// artifacts directory (`agents::artifacts_instructions`), so Arc can
/// read what it writes. No apostrophes, so it reads the same once shell
/// quoted.
pub(crate) fn instructions() -> String {
    format!(
        "A plan is a folder {PLANS_FOLDER}/<name>/ in the artifacts directory, \
         shown on the Plans page of the project. {PLAN_FILE} is its entry point: \
         a # title, then ## sections of short lines, each a - line, \
         grouped under a **bold** line alone when a section is long. \
         A line ends with [→](<section>/<n>.md) to link the detail file that holds its details \
         and the conversation that led to it. Detail files are numbered 01.md, 02.md and so on \
         in a folder per section, and a section heading links the folder index 00.md, \
         which lists every item of the section, including dropped ones. \
         A line starting with - [ ] is not agreed yet, and a line with no box is settled. \
         Settle a line by removing its box, never by writing - [x], \
         and only once the person agrees. A dropped line leaves {PLAN_FILE} and stays in its 00.md. \
         An extra file of a detail file is named <n>.md.<name>.<ext>, such as 01.md.screenshot.png."
    )
}

#[derive(Debug, Error)]
pub enum PlanError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error("no plan file {path}")]
    NotFound { path: String },
    #[error("the path {path} is not inside the plan")]
    PathRefused { path: String },
    #[error("{path} is too large to show")]
    TooLarge { path: String },
    #[error("{path} is not text")]
    NotText { path: String },
    #[error("the plan could not be read: {0}")]
    Read(String),
    #[error("the file could not be opened in the editor: {0}")]
    Editor(String),
}

/// A plan, as the plans index shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSummary {
    /// The plan's folder name.
    pub slug: String,
    /// plan.md's `# ` line, or the slug.
    pub title: String,
    /// How many of plan.md's lines are open.
    pub open_count: usize,
    /// When a file of the plan last changed.
    pub modified_at: DateTime<Utc>,
}

/// A project's plans.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlansList {
    /// The folder the plans are in, on the server's disk.
    pub directory: String,
    /// The last changed first.
    pub plans: Vec<PlanSummary>,
}

/// A plan's open lines under one of plan.md's `## ` headings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanOpenSection {
    /// The heading's words as HTML; empty for lines before any heading.
    pub html: String,
    pub lines: Vec<PlanLine>,
}

/// A plan: its plan.md as lines, and its open lines by section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub slug: String,
    pub title: String,
    /// The plan's folder, on the server's disk.
    pub directory: String,
    pub file: PlanFile,
    pub open: Vec<PlanOpenSection>,
}

/// The project's plans, the last changed first. A folder of `plans/`
/// with no plan.md isn't one.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<PlansList, PlanError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/plans");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    let directory = PathBuf::from(&project.artifacts_directory).join(PLANS_FOLDER);
    let folder = directory.clone();
    let plans = tokio::task::spawn_blocking(move || list_in(&folder))
        .await
        .map_err(|error| PlanError::Read(error.to_string()))??;
    Ok(PlansList {
        directory: directory.to_string_lossy().into_owned(),
        plans,
    })
}

/// The project's plan `slug`: its plan.md, as lines, and its open lines.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    slug: &str,
) -> Result<Plan, PlanError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!(
            "/api/projects/{project_id}/plans/{}",
            artifacts::encoded_segments(slug)
        );
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let directory = directory_of(deployment, user, project_id, slug).await?;
    let slug = slug.to_string();
    tokio::task::spawn_blocking(move || get_in(&directory, &slug))
        .await
        .map_err(|error| PlanError::Read(error.to_string()))?
}

/// The folder of the project's plan `slug`, refused when the slug isn't
/// a plain folder name.
pub(crate) async fn directory_of(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    slug: &str,
) -> Result<PathBuf, PlanError> {
    plain_slug(slug)?;
    let project = projects::get(deployment, user, project_id).await?;
    folder_in(&project.artifacts_directory, slug)
}

/// The folder of the plan `slug` in the artifacts directory, refused
/// when the slug isn't a plain folder name.
pub(crate) fn folder_in(artifacts_directory: &str, slug: &str) -> Result<PathBuf, PlanError> {
    plain_slug(slug)?;
    Ok(PathBuf::from(artifacts_directory)
        .join(PLANS_FOLDER)
        .join(slug))
}

/// Refuses a slug that isn't a plain folder name.
fn plain_slug(slug: &str) -> Result<(), PlanError> {
    let mut components = Path::new(slug).components();
    let plain = matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    ) && !slug.starts_with('.');
    if !plain {
        return Err(PlanError::PathRefused {
            path: slug.to_string(),
        });
    }
    Ok(())
}

fn get_in(directory: &Path, slug: &str) -> Result<Plan, PlanError> {
    let file = plans_files::read_in(directory, slug, PLAN_FILE)?;
    Ok(Plan {
        slug: slug.to_string(),
        title: file.title.clone().unwrap_or_else(|| slug.to_string()),
        directory: directory.to_string_lossy().into_owned(),
        open: open_sections(&file.lines),
        file,
    })
}

/// The open lines, each under the `## ` heading before it.
fn open_sections(lines: &[PlanLine]) -> Vec<PlanOpenSection> {
    let mut sections: Vec<PlanOpenSection> = Vec::new();
    let mut heading = String::new();
    for line in lines {
        if line.kind == PlanLineKind::Heading && line.level == 2 {
            heading = line.html.clone();
        } else if line.open {
            match sections.last_mut() {
                Some(section) if section.html == heading => section.lines.push(line.clone()),
                _ => sections.push(PlanOpenSection {
                    html: heading.clone(),
                    lines: vec![line.clone()],
                }),
            }
        }
    }
    sections
}

/// Every plan in `directory`, the last changed first. A missing
/// directory has none.
fn list_in(directory: &Path) -> Result<Vec<PlanSummary>, PlanError> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(PlanError::Read(format!("{}: {error}", directory.display()))),
    };
    let mut plans = Vec::new();
    for entry in entries.flatten() {
        let slug = entry.file_name().to_string_lossy().into_owned();
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if slug.starts_with('.') || !is_folder {
            continue;
        }
        let folder = entry.path();
        let Ok(file) = plans_files::read_in(&folder, &slug, PLAN_FILE) else {
            continue;
        };
        plans.push(PlanSummary {
            title: file.title.clone().unwrap_or_else(|| slug.clone()),
            open_count: file.lines.iter().filter(|line| line.open).count(),
            modified_at: last_change_in(&folder).max(file.modified_at),
            slug,
        });
    }
    plans.sort_by(|a, b| {
        b.modified_at
            .cmp(&a.modified_at)
            .then_with(|| a.slug.cmp(&b.slug))
    });
    Ok(plans)
}

/// When a file of the folder last changed, looking at a bounded number.
fn last_change_in(folder: &Path) -> DateTime<Utc> {
    let mut newest = SystemTime::UNIX_EPOCH;
    let mut looked_at = 0;
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if looked_at == MAX_FILES_LOOKED_AT {
                return DateTime::<Utc>::from(newest);
            }
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                looked_at += 1;
                if let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) {
                    newest = newest.max(modified);
                }
            }
        }
    }
    DateTime::<Utc>::from(newest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, text).expect("written");
    }

    #[test]
    fn plans_instructions_have_no_apostrophes() {
        let instructions = instructions();
        assert!(instructions.contains("plans/<name>/"), "{instructions}");
        assert!(!instructions.contains('\''), "{instructions}");
    }

    const PLAN: &str = "# Plans in Arc\n\n- [ ] Before any heading\n\n## Requirements\n\n- Settled\n- [ ] Not agreed yet\n\n## Questions\n\n**Design**\n- [ ] Where does a → open? [→](questions/05.md)\n- [ ] One agent per file? [→](questions/06.md)\n";

    #[test]
    fn plans_list_in_gives_each_folder_with_a_plan() {
        let folder = tempfile::tempdir().expect("a folder");
        let plans = folder.path().join("plans");
        write(&plans.join("plans-in-arc/plan.md"), PLAN);
        write(&plans.join("untitled/plan.md"), "- [ ] Only a line\n");
        write(&plans.join("no-plan/notes.md"), "# Notes");
        write(&plans.join(".hidden/plan.md"), "# Hidden");
        write(&plans.join("loose.md"), "# Loose");

        let mut listed = list_in(&plans).expect("listed");
        listed.sort_by(|a, b| a.slug.cmp(&b.slug));

        let summaries: Vec<_> = listed
            .iter()
            .map(|plan| (plan.slug.as_str(), plan.title.as_str(), plan.open_count))
            .collect();
        assert_eq!(
            summaries,
            [
                ("plans-in-arc", "Plans in Arc", 4),
                ("untitled", "untitled", 1)
            ]
        );
        assert_eq!(list_in(&folder.path().join("missing")).expect("listed"), []);
    }

    #[test]
    fn plans_get_in_gives_the_open_lines_by_section() {
        let folder = tempfile::tempdir().expect("a folder");
        let directory = folder.path().join("plans-in-arc");
        write(&directory.join("plan.md"), PLAN);

        let plan = get_in(&directory, "plans-in-arc").expect("read");

        assert_eq!(plan.title, "Plans in Arc");
        let open: Vec<_> = plan
            .open
            .iter()
            .map(|section| {
                (
                    section.html.as_str(),
                    section
                        .lines
                        .iter()
                        .map(|line| line.html.as_str())
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            open,
            [
                ("", vec!["Before any heading"]),
                ("Requirements", vec!["Not agreed yet"]),
                (
                    "Questions",
                    vec!["Where does a → open?", "One agent per file?"]
                ),
            ]
        );
    }

    #[test]
    fn plans_get_in_is_not_found_without_a_plan_md() {
        let folder = tempfile::tempdir().expect("a folder");
        assert!(matches!(
            get_in(folder.path(), "empty"),
            Err(PlanError::NotFound { .. })
        ));
    }
}
