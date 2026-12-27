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

use crate::app::agents::{self, AgentError, AgentNew, AgentSettings};
use crate::app::artifacts;
use crate::app::plans_files::{self, PlanFile, PlanLine, PlanLineKind};
use crate::app::projects::{self, ProjectError};
use crate::app::users::UserError;
use crate::data::app_agents::{self, Agent, AgentProgram, AgentTerminal};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::sync::online_reads::{self, OnlineReadError};

/// The folder of the artifacts directory that holds the plans.
pub const PLANS_FOLDER: &str = "plans";
/// A plan's entry point, in its folder.
pub const PLAN_FILE: &str = "plan.md";
/// The folder of the artifacts directory New plan writes its prompts in.
const PROMPTS_FOLDER: &str = "plan-prompts";
/// The longest name a new plan takes.
const MAX_NAME_LENGTH: usize = 200;
/// The folder names a plan can't have, since its pages' paths use them:
/// `/projects/:id/plans/new`.
const RESERVED_SLUGS: [&str; 1] = ["new"];
/// The longest folder name a new plan's name gives.
const MAX_SLUG_LENGTH: usize = 60;
/// The sections New plan writes, each with its folder's `00.md`.
const FIRST_SECTIONS: [(&str, &str, &str); 3] = [
    (
        "Overview",
        "overview",
        "What the plan is for, and who it is for.",
    ),
    (
        "Requirements",
        "requirements",
        "Every requirement, including dropped ones.",
    ),
    (
        "Questions",
        "questions",
        "Every question raised, including ones not in plan.md. A question leaves plan.md when it is dropped, and stays here.",
    ),
];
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
    #[error("a plan needs a name with a letter or a digit")]
    NameBlank,
    #[error("a plan's name is at most {MAX_NAME_LENGTH} characters")]
    NameTooLong,
    #[error("a plan can't be named {slug}, which the pages use")]
    NameReserved { slug: String },
    #[error("there is already a plan in {slug}")]
    Exists { slug: String },
    #[error("the plan could not be written: {0}")]
    Write(String),
    #[error(transparent)]
    Agent(#[from] AgentError),
}

/// What New plan asks for: the plan's name, which gives its folder, the
/// agent's first prompt, and the agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanNew {
    pub name: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub agent: AgentProgram,
    #[serde(default)]
    pub terminal: AgentTerminal,
}

/// The plan New plan wrote, and the agent writing the rest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanCreated {
    pub slug: String,
    pub agent: Agent,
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

/// Starts a plan on the server: writes its folder, from its name, with
/// its plan.md and first sections, then starts its agent with the
/// prompt. Refused when the folder is taken.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &PlanNew,
) -> Result<PlanCreated, PlanError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()).into());
    }
    let settings = AgentSettings::for_project(deployment, user, project_id).await?;
    create_with(deployment, user, project_id, new, &settings).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    project_id: Uuid,
    new: &PlanNew,
) -> Result<PlanCreated, PlanError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new).map_err(|error| PlanError::Write(error.to_string()))?;
    let path = format!("/api/projects/{project_id}/plans");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, Some(&body))
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    serde_json::from_value(answer).map_err(|error| PlanError::Read(error.to_string()))
}

/// `create`, with the terminal settings given.
pub(crate) async fn create_with(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &PlanNew,
    settings: &AgentSettings,
) -> Result<PlanCreated, PlanError> {
    let name = checked_name(&new.name)?;
    let slug = slug_of(&name);
    let project = projects::get(deployment, user, project_id).await?;
    let folder = folder_in(&project.artifacts_directory, &slug)?;
    let prompt_file = PathBuf::from(&project.artifacts_directory)
        .join(PROMPTS_FOLDER)
        .join(format!("{slug}.md"));
    let prompt = first_prompt(&name, &folder, new.prompt.trim());
    let written = {
        let (folder, prompt_file, name, slug) = (
            folder.clone(),
            prompt_file.clone(),
            name.clone(),
            slug.clone(),
        );
        tokio::task::spawn_blocking(move || {
            write_first_files(&folder, &slug, &name)?;
            write_prompt(&prompt_file, &prompt)
        })
        .await
        .map_err(|error| PlanError::Write(error.to_string()))?
    };
    if let Err(error) = written {
        if !matches!(error, PlanError::Exists { .. }) {
            remove_folder(&folder).await;
        }
        return Err(error);
    }
    let agent_new = AgentNew {
        name: agent_name(&slug),
        agent: new.agent,
        terminal: new.terminal,
    };
    match agents::create_with_first_prompt(
        deployment,
        user,
        project_id,
        &agent_new,
        &prompt_file,
        settings,
    )
    .await
    {
        Ok(agent) => Ok(PlanCreated { slug, agent }),
        Err(error) => {
            remove_folder(&folder).await;
            Err(error.into())
        }
    }
}

/// The name, trimmed, refused when blank, too long or reserved.
fn checked_name(name: &str) -> Result<String, PlanError> {
    let name = name.trim();
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(PlanError::NameTooLong);
    }
    let slug = slug_of(name);
    if slug.is_empty() {
        return Err(PlanError::NameBlank);
    }
    if RESERVED_SLUGS.contains(&slug.as_str()) {
        return Err(PlanError::NameReserved { slug });
    }
    Ok(name.to_string())
}

/// The folder name a plan's name gives: its letters and digits in lower
/// case, with a `-` between words, at most `MAX_SLUG_LENGTH` characters.
fn slug_of(name: &str) -> String {
    let words: Vec<String> = name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut slug = String::new();
    for word in words {
        let separator = usize::from(!slug.is_empty());
        if slug.chars().count() + separator + word.chars().count() > MAX_SLUG_LENGTH {
            if slug.is_empty() {
                slug = word.chars().take(MAX_SLUG_LENGTH).collect();
            }
            break;
        }
        if separator == 1 {
            slug.push('-');
        }
        slug.push_str(&word);
    }
    slug
}

/// The plan agent's name, as terminals and transcripts keep it: `Plan
/// <slug>`. Not translated.
fn agent_name(slug: &str) -> String {
    let name = format!("Plan {slug}");
    name.chars().take(app_agents::MAX_NAME_LENGTH).collect()
}

/// What the plan's agent starts with: which plan it is and where, then
/// the person's prompt, or a question when there is none.
fn first_prompt(name: &str, folder: &Path, prompt: &str) -> String {
    let folder = folder.display();
    let asked = if prompt.is_empty() {
        "Ask me what the plan is for."
    } else {
        prompt
    };
    format!(
        "This is the plan {name}, in {folder}. Arc wrote its {PLAN_FILE} with the title \
         and the first sections; write the rest with me.\n\n{asked}\n"
    )
}

/// Writes the plan's folder, refused when it exists: plan.md with the
/// title and a line per section, and each section's `00.md`.
fn write_first_files(folder: &Path, slug: &str, name: &str) -> Result<(), PlanError> {
    let write_error = |error: std::io::Error| PlanError::Write(error.to_string());
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent).map_err(write_error)?;
    }
    match std::fs::create_dir(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(PlanError::Exists {
                slug: format!("{PLANS_FOLDER}/{slug}/"),
            });
        }
        Err(error) => return Err(write_error(error)),
    }
    let mut plan = format!("# {name}\n");
    for (heading, section, about) in FIRST_SECTIONS {
        plan.push_str(&format!("\n## {heading} [→]({section}/00.md)\n"));
        let section_folder = folder.join(section);
        std::fs::create_dir(&section_folder).map_err(write_error)?;
        std::fs::write(
            section_folder.join("00.md"),
            format!("# {heading}\n\n{about}\n"),
        )
        .map_err(write_error)?;
    }
    std::fs::write(folder.join(PLAN_FILE), plan).map_err(write_error)
}

fn write_prompt(file: &Path, prompt: &str) -> Result<(), PlanError> {
    let write_error = |error: std::io::Error| PlanError::Write(error.to_string());
    if let Some(directory) = file.parent() {
        std::fs::create_dir_all(directory).map_err(write_error)?;
    }
    std::fs::write(file, prompt).map_err(write_error)
}

/// Removes the folder New plan just wrote, when its agent didn't start,
/// so the name can be tried again.
async fn remove_folder(folder: &Path) {
    let _ = tokio::fs::remove_dir_all(folder).await;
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
    use crate::app::agents::tests::test_settings;
    use crate::app::posts::tests::user;
    use crate::app::reviews_comments::tests::changed_project;
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    fn plan_new(name: &str, prompt: &str) -> PlanNew {
        PlanNew {
            name: name.to_string(),
            prompt: prompt.to_string(),
            agent: AgentProgram::Claude,
            terminal: AgentTerminal::Tmux,
        }
    }

    #[test]
    fn plans_slug_of_keeps_words_in_lower_case() {
        assert_eq!(slug_of("  Billing v2: for Teams! "), "billing-v2-for-teams");
        assert_eq!(slug_of("Café menü"), "café-menü");
        assert_eq!(slug_of("--- ..."), "");
        let long = slug_of(&"word ".repeat(30));
        assert!(long.chars().count() <= MAX_SLUG_LENGTH, "{long}");
        assert!(!long.ends_with('-'), "{long}");
        assert_eq!(slug_of(&"a".repeat(70)).chars().count(), MAX_SLUG_LENGTH);
    }

    #[test]
    fn plans_checked_name_refuses_blank_and_long_names() {
        assert_eq!(checked_name(" Billing ").expect("a name"), "Billing");
        assert!(matches!(checked_name(" ?! "), Err(PlanError::NameBlank)));
        assert!(matches!(
            checked_name("New"),
            Err(PlanError::NameReserved { .. })
        ));
        assert!(matches!(
            checked_name(&"a".repeat(MAX_NAME_LENGTH + 1)),
            Err(PlanError::NameTooLong)
        ));
    }

    #[tokio::test]
    async fn plans_create_writes_the_plan_and_starts_its_agent() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("plans-create");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);

            let created = create_with(
                &deployment,
                &alice,
                project.id,
                &plan_new("Billing v2", "Interview me."),
                &settings,
            )
            .await
            .expect("a plan");

            assert_eq!(created.slug, "billing-v2");
            assert_eq!(created.agent.name, "Plan billing-v2");
            assert_eq!(
                terminals
                    .tmux
                    .has_session(&created.agent.terminal_session_id)
                    .await,
                Ok(true)
            );
            let plan = get(&deployment, &alice, project.id, "billing-v2")
                .await
                .expect("the plan");
            assert_eq!(plan.title, "Billing v2");
            let artifacts = Path::new(&project.artifacts_directory);
            let questions =
                std::fs::read_to_string(artifacts.join("plans/billing-v2/questions/00.md"))
                    .expect("the questions' index");
            assert!(questions.starts_with("# Questions\n"), "{questions}");
            let prompt = std::fs::read_to_string(artifacts.join("plan-prompts/billing-v2.md"))
                .expect("the prompt");
            assert!(
                prompt.starts_with("This is the plan Billing v2, in "),
                "{prompt}"
            );
            assert!(prompt.ends_with("\n\nInterview me.\n"), "{prompt}");

            let again = create_with(
                &deployment,
                &alice,
                project.id,
                &plan_new("billing  V2", ""),
                &settings,
            )
            .await;
            assert!(
                matches!(&again, Err(PlanError::Exists { slug }) if slug == "plans/billing-v2/"),
                "{again:?}"
            );
            assert!(artifacts.join("plans/billing-v2/plan.md").is_file());
        })
        .await;
    }

    #[tokio::test]
    async fn plans_create_removes_the_folder_when_the_agent_does_not_start() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("plans-create-refused");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let in_rex = PlanNew {
                terminal: AgentTerminal::Rex,
                ..plan_new("Billing", "")
            };

            let refused = create_with(
                &deployment,
                &alice,
                project.id,
                &in_rex,
                &test_settings(&terminals),
            )
            .await;

            assert!(matches!(refused, Err(PlanError::Agent(_))), "{refused:?}");
            let plan_folder = Path::new(&project.artifacts_directory).join("plans/billing");
            assert!(!plan_folder.exists());
        })
        .await;
    }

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
