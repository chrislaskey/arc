//! Reviews: comments on lines of a project's code, or of one of its
//! plans' files, sent together to an agent of their own, see
//! `docs/suggestions/arc-code-reviews.md` and `docs/suggestions/arc-plans.md`. An
//! online table, as projects are: the server holds it, so a device asks
//! it for every read and write. A review is a draft until it is
//! submitted; a person's first comment in a project makes their draft,
//! see `app::reviews_comments`.
//!
//! Submitting a review starts its agent in the project, as the event is
//! applied: Arc writes the review's prompt, every comment numbered with
//! its file, line and code, to `reviews/<number>/prompt.md` in the
//! project's artifacts directory, and the agent starts with it. The
//! agent answers each comment under a heading with its number.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use uuid::Uuid;

use crate::app::agents::{self, AgentError, AgentSettings, AgentStart};
use crate::app::artifacts;
use crate::app::plans;
use crate::app::projects::{self, ProjectError};
use crate::app::reviews_comments;
use crate::app::reviews_places::{self, ReviewCommentPlace};
use crate::app::users::UserError;
use crate::data::app_agents::{AgentProgram, AgentTerminal};
use crate::data::app_events::{self, Conflicts, Event, EventKind};
use crate::data::app_projects::{self, Project, ProjectStatus};
use crate::data::app_reviews::{self, Review, ReviewInvalid, TABLE};
use crate::data::app_reviews_comments::{self, ReviewComment, ReviewCommentInvalid};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::helpers::json;
use crate::services::git_diffs::{self, FileContents, GitDiffError};
use crate::sync::TableRow;
use crate::sync::event_table::{EventTable, Mode, Owner};
use crate::sync::events::{self, Answer, AnswerStatus};
use crate::sync::online_reads::{self, OnlineReadError};
use crate::sync::online_writes::{self, OnlineWriteError};
use crate::sync::synced_table::TableError;

/// The fields a submit sets.
const SUBMIT_FIELDS: &[&str] = &["note", "submitted_at"];
/// Where a refusal from the agent's terminal starts its reason, as
/// `agents::StartRefusal` writes it.
const TERMINAL_REFUSAL: &str = "terminal: ";

/// What Submit sends: a note about the whole review, which may be blank.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewSubmit {
    #[serde(default)]
    pub note: String,
}

/// A review with its live comments, by file, then line, and where each
/// comment's line is now in the working tree: none when the project has
/// no worktree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewWithComments {
    pub review: Review,
    pub comments: Vec<ReviewComment>,
    #[serde(default)]
    pub places: Vec<ReviewCommentPlace>,
}

#[derive(Debug, Error)]
pub enum ReviewError {
    #[error("review {id} not found")]
    NotFound { id: Uuid },
    #[error("comment {id} not found")]
    CommentNotFound { id: Uuid },
    #[error("the project was not found")]
    ProjectNotFound,
    #[error("the project is not active, so it has no code to comment on")]
    ProjectNotActive,
    #[error("the file is not one the project changed")]
    PathNotChanged,
    #[error("the file is not in the plan")]
    PlanFileMissing,
    #[error("the file has no line {0}")]
    LineMissing(i32),
    #[error("only the comment's writer may change it")]
    NotOwner,
    #[error("the review was sent, so its comments can't be changed")]
    ReviewSubmitted,
    #[error("the review is a draft, so its comments can't be resolved yet")]
    ReviewNotSubmitted,
    #[error("the review has no comments to send")]
    ReviewEmpty,
    #[error("{0}")]
    Terminal(String),
    #[error(transparent)]
    Validation(#[from] ReviewInvalid),
    #[error(transparent)]
    CommentValidation(#[from] ReviewCommentInvalid),
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the change was refused: {0}")]
    Rejected(String),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Agent(#[from] AgentError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    OnlineWrite(OnlineWriteError),
    #[error(transparent)]
    Record(#[from] crate::sync::events::RecordError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Where a refusal from git starts its reason.
pub(crate) const GIT_REFUSAL: &str = "git: ";

/// A refusal by its reason, as the server answers it.
pub(crate) fn refused(reason: String) -> ReviewError {
    if let Some(error) = reason.strip_prefix(GIT_REFUSAL) {
        return ReviewError::Git(error.to_string());
    }
    if let Some(error) = reason.strip_prefix(TERMINAL_REFUSAL) {
        return ReviewError::Terminal(error.to_string());
    }
    if let Some(error) = reason.strip_prefix("invalid: ") {
        return ReviewError::Invalid(error.to_string());
    }
    if let Some(line) = reason.strip_prefix("line_missing: ") {
        return ReviewError::LineMissing(line.parse().unwrap_or_default());
    }
    match reason.as_str() {
        "project_not_found" => ReviewError::ProjectNotFound,
        "project_not_active" | "worktree_missing" => ReviewError::ProjectNotActive,
        "review_empty" => ReviewError::ReviewEmpty,
        "not_found" => ReviewError::Rejected(reason),
        "path_not_changed" => ReviewError::PathNotChanged,
        "plan_file_missing" => ReviewError::PlanFileMissing,
        "not_owner" => ReviewError::NotOwner,
        "review_submitted" => ReviewError::ReviewSubmitted,
        "review_not_submitted" => ReviewError::ReviewNotSubmitted,
        _ => ReviewError::Rejected(reason),
    }
}

impl From<OnlineWriteError> for ReviewError {
    fn from(error: OnlineWriteError) -> ReviewError {
        match error {
            OnlineWriteError::Rejected(reason) => refused(reason),
            error => ReviewError::OnlineWrite(error),
        }
    }
}

impl From<serde_json::Error> for ReviewError {
    fn from(error: serde_json::Error) -> ReviewError {
        ReviewError::Invalid(error.to_string())
    }
}

impl From<GitDiffError> for ReviewError {
    fn from(error: GitDiffError) -> ReviewError {
        ReviewError::Git(error.to_string())
    }
}

/// The project's reviews of its code the user sees, newest first, each
/// with its comments: every submitted review, and the user's own draft.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Vec<ReviewWithComments>, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/reviews");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let reviews = app_reviews::list_visible_in_project(&mut tx, user.id, project_id).await?;
    let comments =
        app_reviews_comments::list_visible_in_project(&mut tx, user.id, project_id).await?;
    let project = app_projects::get_visible(&mut tx, user.id, project_id).await?;
    tx.commit().await?;
    let places = places_in(project.as_ref(), None, &comments).await;
    Ok(with_comments(reviews, comments, &places))
}

/// The reviews of the project's plan `plan` the user sees, newest first,
/// each with its comments, as `list`.
pub async fn list_in_plan(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    plan: &str,
) -> Result<Vec<ReviewWithComments>, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!(
            "/api/projects/{project_id}/plans/{}/reviews",
            artifacts::encoded_segments(plan)
        );
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let reviews = app_reviews::list_visible_in_plan(&mut tx, user.id, project_id, plan).await?;
    let comments =
        app_reviews_comments::list_visible_in_project(&mut tx, user.id, project_id).await?;
    let project = app_projects::get_visible(&mut tx, user.id, project_id).await?;
    tx.commit().await?;
    let comments: Vec<ReviewComment> = comments
        .into_iter()
        .filter(|comment| reviews.iter().any(|review| review.id == comment.review_id))
        .collect();
    let places = places_in(project.as_ref(), Some(plan), &comments).await;
    Ok(with_comments(reviews, comments, &places))
}

/// Each review with its own comments and their places, in the order
/// given.
fn with_comments(
    reviews: Vec<Review>,
    comments: Vec<ReviewComment>,
    places: &[ReviewCommentPlace],
) -> Vec<ReviewWithComments> {
    reviews
        .into_iter()
        .map(|review| {
            let comments: Vec<ReviewComment> = comments
                .iter()
                .filter(|comment| comment.review_id == review.id)
                .cloned()
                .collect();
            let places = places
                .iter()
                .filter(|place| {
                    comments
                        .iter()
                        .any(|comment| comment.id == place.comment_id)
                })
                .cloned()
                .collect();
            ReviewWithComments {
                review,
                comments,
                places,
            }
        })
        .collect()
}

/// Where the comments' lines are now: in the plan's folder, for a review
/// of the plan `plan`, else in the project's worktree, none when it is
/// merged or closed, so has none.
async fn places_in(
    project: Option<&Project>,
    plan: Option<&str>,
    comments: &[ReviewComment],
) -> Vec<ReviewCommentPlace> {
    match (project, plan) {
        (Some(project), Some(plan)) => match plans::folder_in(&project.artifacts_directory, plan) {
            Ok(folder) => reviews_places::list_in(&folder, comments).await,
            Err(_) => Vec::new(),
        },
        (Some(project), None) if project.status == ProjectStatus::Active => {
            reviews_places::list_in(Path::new(&project.worktree_path), comments).await
        }
        _ => Vec::new(),
    }
}

/// One review the user sees, with its comments.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<ReviewWithComments, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        return Ok(online_reads::get(deployment, &format!("/api/reviews/{id}")).await?);
    }
    let mut tx = deployment.begin().await?;
    let review = app_reviews::get_visible(&mut tx, user.id, id).await?;
    let Some(review) = review else {
        return Err(ReviewError::NotFound { id });
    };
    let comments = app_reviews_comments::list_in_review(&mut tx, review.id).await?;
    let project = app_projects::get_visible(&mut tx, user.id, review.project_id).await?;
    tx.commit().await?;
    let places = places_in(project.as_ref(), review.plan.as_deref(), &comments).await;
    Ok(ReviewWithComments {
        review,
        comments,
        places,
    })
}

/// Sends the user's draft review to a new agent of the project, started
/// on the server's machine with the review's prompt. The next comment
/// starts the next draft.
pub async fn submit(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    submit: &ReviewSubmit,
) -> Result<ReviewWithComments, ReviewError> {
    submit_with(deployment, user, id, submit, None).await
}

/// `submit`, with the terminal settings given, or detected on the
/// server when none are.
pub(crate) async fn submit_with(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    submit: &ReviewSubmit,
    settings: Option<AgentSettings>,
) -> Result<ReviewWithComments, ReviewError> {
    let note = app_reviews::checked_note(&submit.note)?;
    let shown = get(deployment, user, id).await?;
    let review = shown.review;
    let made_at = now();
    let event = Event::update(
        TABLE,
        review.id,
        review.version,
        json::object_fields(json!({ "note": review.note, "submitted_at": null })),
        json::object_fields(json!({ "note": note, "submitted_at": made_at })),
        made_at,
    );
    if projects::asks_the_server(deployment).await? {
        online_writes::send(deployment, user, event).await?;
        return get(deployment, user, id).await;
    }
    let settings = match settings {
        Some(settings) => settings,
        None => AgentSettings::detected().await.clone(),
    };
    let mut tx = deployment.begin().await?;
    let answer = apply_in(&mut tx, deployment.role, user, &event, &settings).await?;
    tx.commit().await?;
    if answer.status == AnswerStatus::Rejected {
        return Err(refused(
            answer.reason.unwrap_or_else(|| "rejected".to_string()),
        ));
    }
    get(deployment, user, id).await
}

/// Closes the user's sent review: resolves each of its comments not yet
/// resolved, and stops its agent, when it still runs. A review whose
/// comments are all resolved is closed.
pub async fn close(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<ReviewWithComments, ReviewError> {
    close_with(deployment, user, id, None).await
}

/// `close`, with the terminal settings given, or detected on the server
/// when none are.
pub(crate) async fn close_with(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    settings: Option<AgentSettings>,
) -> Result<ReviewWithComments, ReviewError> {
    let shown = get(deployment, user, id).await?;
    if shown.review.user_id != user.id {
        return Err(ReviewError::NotOwner);
    }
    if shown.review.submitted_at.is_none() {
        return Err(ReviewError::ReviewNotSubmitted);
    }
    for comment in shown
        .comments
        .iter()
        .filter(|comment| comment.resolved_at.is_none())
    {
        reviews_comments::resolve_with(deployment, user, comment.id, true, settings.clone())
            .await?;
    }
    if let Some(agent_id) = shown.review.agent_id {
        agent_stopped(deployment, user, agent_id, settings).await?;
    }
    get(deployment, user, id).await
}

/// Stops the agent of the user's sent plan review once its comments are
/// all resolved: the review is then closed.
pub(crate) async fn stop_plan_agent_when_resolved(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    settings: Option<AgentSettings>,
) -> Result<(), ReviewError> {
    let shown = get(deployment, user, id).await?;
    let review = &shown.review;
    let closed = review.plan.is_some()
        && review.user_id == user.id
        && review.submitted_at.is_some()
        && shown
            .comments
            .iter()
            .all(|comment| comment.resolved_at.is_some());
    match review.agent_id {
        Some(agent_id) if closed => agent_stopped(deployment, user, agent_id, settings).await,
        _ => Ok(()),
    }
}

/// Stops the agent, when it still runs.
async fn agent_stopped(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
    settings: Option<AgentSettings>,
) -> Result<(), ReviewError> {
    match agents::delete_with(deployment, user, agent_id, settings).await {
        Ok(()) | Err(AgentError::NotFound { .. }) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// The review as it travels on the wire.
pub fn table_row(review: &Review) -> Result<TableRow, ReviewError> {
    Ok(TableRow {
        table: TABLE.to_string(),
        row: serde_json::to_value(review)?,
    })
}

/// Applies the event in the transaction, on the server: a submit, the
/// one change a review takes. The review must be the user's draft, with
/// comments, in an active project. Writes the prompt, starts the agent
/// with it, then marks the review submitted. A device holds no reviews,
/// so applies none.
async fn apply_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
) -> Result<Answer, ReviewError> {
    if role == Role::Device {
        return rejected(event, "online_only", None);
    }
    if let Some(recorded) = app_events::get(tx, event.id).await? {
        let review = app_reviews::get(tx, event.row_id).await?;
        let server = review.as_ref().map(table_row).transpose()?;
        return Ok(recorded.answer(server));
    }
    if event.kind != EventKind::Update {
        return rejected(event, "not_editable", None);
    }
    if let Some(reason) = events::not_editable(&event.changes, SUBMIT_FIELDS) {
        return rejected(event, reason, None);
    }
    let submitting = event
        .changes
        .get("submitted_at")
        .is_some_and(|value| !value.is_null());
    if !submitting {
        return rejected(event, "not_editable", None);
    }
    let Some(review) = app_reviews::get_visible(tx, user.id, event.row_id).await? else {
        return rejected(event, "not_found", None);
    };
    if review.user_id != user.id {
        return rejected(event, "not_owner", Some(review));
    }
    if review.submitted_at.is_some() {
        return rejected(event, "review_submitted", Some(review));
    }
    let note = event
        .changes
        .get("note")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let note = match app_reviews::checked_note(note) {
        Ok(note) => note,
        Err(error) => return rejected(event, format!("invalid: {error}"), Some(review)),
    };
    let comments = app_reviews_comments::list_in_review(tx, review.id).await?;
    if comments.is_empty() {
        return rejected(event, "review_empty", Some(review));
    }
    let Some(project) = app_projects::get_visible(tx, user.id, review.project_id).await? else {
        return rejected(event, "project_not_found", Some(review));
    };
    if project.status != ProjectStatus::Active {
        return rejected(event, "project_not_active", Some(review));
    }
    let prompt = prompt_for(&project, &review, &note, &comments).await;
    let prompt_file = prompt_file_for(&project, &review);
    if let Err(error) = write_prompt(&prompt_file, &prompt).await {
        return rejected(
            event,
            format!("invalid: the prompt could not be written: {error}"),
            Some(review),
        );
    }
    let name = review_name(&review);
    let start = AgentStart {
        id: Uuid::now_v7(),
        name: &name,
        agent: AgentProgram::Claude,
        terminal: terminal_for(settings),
        inserted_at: now(),
        first_prompt_file: Some(&prompt_file),
    };
    let agent = match agents::start_in(tx, role, user, &project, &start, settings).await? {
        Ok(agent) => agent,
        Err(refusal) => return rejected(event, refusal.reason(), Some(review)),
    };
    let submitted_at = now();
    let written = async {
        let review =
            app_reviews::update_submitted(tx, role, review.id, &note, agent.id, submitted_at)
                .await?;
        let answer = Answer::applied(
            event.id,
            review.version,
            Conflicts::new(),
            table_row(&review)?,
        );
        events::record(tx, user.id, event, &answer).await?;
        Ok::<_, ReviewError>(answer)
    }
    .await;
    if written.is_err() {
        agents::stop_terminal(settings, &agent).await;
    }
    written
}

fn rejected(
    event: &Event,
    reason: impl Into<String>,
    review: Option<Review>,
) -> Result<Answer, ReviewError> {
    let server = review.as_ref().map(table_row).transpose()?;
    Ok(Answer::rejected(event.id, reason, server))
}

/// The agent's name, as the review's: `Review 3`. Not translated, as
/// terminals and transcripts keep it.
fn review_name(review: &Review) -> String {
    format!("Review {}", review.number)
}

/// The terminal a review's agent starts in: Rex when the server has it,
/// as New agent offers first, else tmux.
fn terminal_for(settings: &AgentSettings) -> AgentTerminal {
    if settings.rex.is_some() {
        AgentTerminal::Rex
    } else {
        AgentTerminal::Tmux
    }
}

/// Where the review's prompt is written: `reviews/<number>/prompt.md` in
/// the project's artifacts directory.
fn prompt_file_for(project: &Project, review: &Review) -> PathBuf {
    Path::new(&project.artifacts_directory)
        .join("reviews")
        .join(review.number.to_string())
        .join("prompt.md")
}

async fn write_prompt(file: &Path, prompt: &str) -> std::io::Result<()> {
    if let Some(directory) = file.parent() {
        tokio::fs::create_dir_all(directory).await?;
    }
    tokio::fs::write(file, prompt).await
}

/// The review's prompt: what it is, how to answer, the note, then each
/// comment numbered, with its file, lines, commit, code and words. A
/// review of a plan has its plan's folder, and its files' lines.
pub(crate) async fn prompt_for(
    project: &Project,
    review: &Review,
    note: &str,
    comments: &[ReviewComment],
) -> String {
    if let Some(plan) = &review.plan {
        return plan_prompt_for(project, review, plan, note, comments).await;
    }
    let mut prompt = format!(
        "This is {} of the branch `{}`, written on Arc's Code page: comments on lines of the branch's changes.\n\n\
         Answer each comment on its own, under a heading with its number: `## 1`, `## 2` and so on. \
         Answer questions without changing files; change code only when a comment asks for it.\n",
        review_name(review),
        project.branch,
    );
    if !note.is_empty() {
        prompt.push_str(&format!("\n{note}\n"));
    }
    let worktree = Path::new(&project.worktree_path);
    for (index, comment) in comments.iter().enumerate() {
        let lines = if comment.end_line > comment.line {
            format!("{}-{}", comment.line, comment.end_line)
        } else {
            comment.line.to_string()
        };
        let commit: String = comment.commit_sha.chars().take(7).collect();
        let code = code_of(worktree, comment).await;
        let fence = fence_for(&code);
        prompt.push_str(&format!(
            "\n## {}. {}:{lines} (at {commit})\n\n{fence}\n{code}\n{fence}\n\n{}\n",
            index + 1,
            comment.path,
            comment.body,
        ));
    }
    prompt
}

/// The prompt of a review of the plan `plan`: what it is, where the plan
/// is, how to answer, the note, then each comment numbered, with its
/// file, lines, the lines as the file has them now, and its words.
async fn plan_prompt_for(
    project: &Project,
    review: &Review,
    plan: &str,
    note: &str,
    comments: &[ReviewComment],
) -> String {
    let folder = plans::folder_in(&project.artifacts_directory, plan)
        .unwrap_or_else(|_| Path::new(&project.artifacts_directory).join(plans::PLANS_FOLDER));
    let mut prompt = format!(
        "This is {} of the plan `{plan}`, written on Arc's Plans page: comments on lines of the plan's files, in `{}`. \
         `{}` is the plan's entry point; a line in it with `- [ ]` is not agreed yet.\n\n\
         Answer each comment on its own, under a heading with its number: `## 1`, `## 2` and so on. \
         Answer questions without changing files; change a file only when a comment asks for it, \
         such as to check a line off, which removes its `- [ ]`.\n",
        review_name(review),
        folder.display(),
        plans::PLAN_FILE,
    );
    if !note.is_empty() {
        prompt.push_str(&format!("\n{note}\n"));
    }
    for (index, comment) in comments.iter().enumerate() {
        let lines = if comment.end_line > comment.line {
            format!("{}-{}", comment.line, comment.end_line)
        } else {
            comment.line.to_string()
        };
        let text = code_of(&folder, comment).await;
        let fence = fence_for(&text);
        prompt.push_str(&format!(
            "\n## {}. {}:{lines}\n\n{fence}\n{text}\n{fence}\n\n{}\n",
            index + 1,
            comment.path,
            comment.body,
        ));
    }
    prompt
}

/// The comment's lines as the working tree has them now, or the first
/// line's text as it was kept, when the file can't be read.
async fn code_of(worktree: &Path, comment: &ReviewComment) -> String {
    let Ok(FileContents::Text(text)) =
        git_diffs::file_in_working_tree(worktree, &comment.path).await
    else {
        return comment.line_text.clone();
    };
    let first = usize::try_from(comment.line - 1).unwrap_or_default();
    let count = usize::try_from(comment.end_line - comment.line + 1).unwrap_or(1);
    let lines: Vec<&str> = text.lines().skip(first).take(count).collect();
    if lines.is_empty() {
        return comment.line_text.clone();
    }
    lines.join("\n")
}

/// A Markdown code fence longer than any run of backticks in the code.
fn fence_for(code: &str) -> String {
    let longest = code
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat(longest.max(2) + 1)
}

/// Reviews as an online table, see `online_tables`.
pub struct Online;

#[async_trait]
impl EventTable for Online {
    fn table(&self) -> &'static str {
        TABLE
    }

    fn mode(&self) -> Mode {
        Mode::Online
    }

    fn owner(&self) -> Owner {
        Owner::Parent {
            column: "project_id",
        }
    }

    async fn apply_in(
        &self,
        tx: &mut Transaction,
        role: Role,
        user: &User,
        event: &Event,
    ) -> Result<Answer, TableError> {
        let settings = AgentSettings::detected().await;
        Ok(apply_in(tx, role, user, event, settings).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::test_settings;
    use crate::app::posts::tests::user;
    use crate::app::reviews_comments::{self, tests::changed_project, tests::new_comment};
    use crate::database::{Database, with_each_database};
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    fn server(database: Database) -> Deployment {
        Deployment::new(database, Role::Server)
    }

    fn note(text: &str) -> ReviewSubmit {
        ReviewSubmit {
            note: text.to_string(),
        }
    }

    #[test]
    fn reviews_fence_is_longer_than_the_code_s_backticks() {
        assert_eq!(fence_for("let x = 1;"), "```");
        assert_eq!(fence_for("let s = \"````\";"), "`````");
    }

    #[tokio::test]
    async fn reviews_submit_starts_the_agent_with_every_comment() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("reviews-submit");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let first = reviews_comments::create(
                &deployment,
                &alice,
                project.id,
                &new_comment(2, "Why trim?"),
            )
            .await
            .expect("a comment");
            reviews_comments::create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                .await
                .expect("another");

            let submitted = submit_with(
                &deployment,
                &alice,
                first.review_id,
                &note(" First pass "),
                Some(test_settings(&terminals)),
            )
            .await
            .expect("submitted");

            let review = &submitted.review;
            assert!(review.submitted_at.is_some());
            assert_eq!(review.note, "First pass");
            let agent_id = review.agent_id.expect("an agent");
            let agent = agents::get(&deployment, &alice, agent_id)
                .await
                .expect("the agent");
            assert_eq!(agent.name, "Review 1");
            assert_eq!(
                terminals.tmux.has_session(&agent.terminal_session_id).await,
                Ok(true)
            );
            let prompt_file = Path::new(&project.artifacts_directory).join("reviews/1/prompt.md");
            let prompt = std::fs::read_to_string(prompt_file).expect("the prompt");
            assert!(prompt.contains("This is Review 1 of the branch `sign-in-providers`"));
            assert!(prompt.contains("\nFirst pass\n"));
            assert!(prompt.contains("## 1. src/prompts.rs:1 (at "));
            assert!(prompt.contains("```\nfn create() {\n```\n\nName?\n"));
            assert!(prompt.contains("## 2. src/prompts.rs:2 (at "));

            let edited = reviews_comments::update(&deployment, &alice, first.id, "Changed").await;
            assert!(matches!(edited, Err(ReviewError::ReviewSubmitted)));
            let resolved = reviews_comments::resolve(&deployment, &alice, first.id, true)
                .await
                .expect("resolved");
            assert!(resolved.resolved_at.is_some());
            let next =
                reviews_comments::create(&deployment, &alice, project.id, &new_comment(3, "End?"))
                    .await
                    .expect("the next draft's");
            let listed = list(&deployment, &alice, project.id).await.expect("listed");
            let numbers: Vec<i32> = listed.iter().map(|listed| listed.review.number).collect();
            assert_eq!(numbers, vec![2, 1]);
            assert_eq!(listed[0].comments, vec![next]);
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_submit_refuses_an_empty_draft_a_sent_review_and_a_stranger() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("reviews-refused");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let comment =
                reviews_comments::create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                    .await
                    .expect("a comment");
            let settings = || Some(test_settings(&terminals));

            let stranger =
                submit_with(&deployment, &bob, comment.review_id, &note(""), settings()).await;
            assert!(matches!(stranger, Err(ReviewError::NotFound { .. })));
            reviews_comments::delete(&deployment, &alice, comment.id)
                .await
                .expect("deleted");
            let empty = submit_with(
                &deployment,
                &alice,
                comment.review_id,
                &note(""),
                settings(),
            )
            .await;
            assert!(matches!(empty, Err(ReviewError::ReviewEmpty)));
            reviews_comments::create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                .await
                .expect("a comment");
            submit_with(
                &deployment,
                &alice,
                comment.review_id,
                &note(""),
                settings(),
            )
            .await
            .expect("submitted");
            let again = submit_with(
                &deployment,
                &alice,
                comment.review_id,
                &note(""),
                settings(),
            )
            .await;
            assert!(matches!(again, Err(ReviewError::ReviewSubmitted)));
            let agents = agents::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(agents.len(), 1, "one agent, for the one review sent");
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_resolving_a_plan_review_s_last_comment_stops_its_agent() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("reviews-plan-resolved");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let plan_folder =
                std::path::Path::new(&project.artifacts_directory).join("plans/plans-in-arc");
            std::fs::create_dir_all(&plan_folder).expect("a folder");
            std::fs::write(
                plan_folder.join("plan.md"),
                "# Plan\n\n- [ ] One\n- [ ] Two\n",
            )
            .expect("written");
            let on_plan = |line: i32| reviews_comments::ReviewCommentNew {
                plan: Some("plans-in-arc".to_string()),
                path: "plan.md".to_string(),
                line,
                end_line: None,
                body: "Why?".to_string(),
            };
            let first = reviews_comments::create(&deployment, &alice, project.id, &on_plan(3))
                .await
                .expect("a comment");
            let last = reviews_comments::create(&deployment, &alice, project.id, &on_plan(4))
                .await
                .expect("another");
            let settings = || Some(test_settings(&terminals));
            let sent = submit_with(&deployment, &alice, first.review_id, &note(""), settings())
                .await
                .expect("submitted");
            let agent_id = sent.review.agent_id.expect("an agent");

            reviews_comments::resolve_with(&deployment, &alice, first.id, true, settings())
                .await
                .expect("one resolved");
            assert!(agents::get(&deployment, &alice, agent_id).await.is_ok());
            reviews_comments::resolve_with(&deployment, &alice, last.id, true, settings())
                .await
                .expect("the last resolved");

            assert!(matches!(
                agents::get(&deployment, &alice, agent_id).await,
                Err(AgentError::NotFound { .. })
            ));
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_close_resolves_every_comment_and_stops_the_agent() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("reviews-close");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let comment =
                reviews_comments::create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                    .await
                    .expect("a comment");
            reviews_comments::create(&deployment, &alice, project.id, &new_comment(2, "Trim?"))
                .await
                .expect("another");
            let settings = || Some(test_settings(&terminals));
            let draft = close_with(&deployment, &alice, comment.review_id, settings()).await;
            assert!(matches!(draft, Err(ReviewError::ReviewNotSubmitted)));
            let sent = submit_with(
                &deployment,
                &alice,
                comment.review_id,
                &note(""),
                settings(),
            )
            .await
            .expect("submitted");
            let agent_id = sent.review.agent_id.expect("an agent");
            reviews_comments::resolve(&deployment, &alice, comment.id, true)
                .await
                .expect("one resolved first");

            let closed = close_with(&deployment, &alice, comment.review_id, settings())
                .await
                .expect("closed");

            assert!(
                closed
                    .comments
                    .iter()
                    .all(|comment| comment.resolved_at.is_some())
            );
            assert!(matches!(
                agents::get(&deployment, &alice, agent_id).await,
                Err(AgentError::NotFound { .. })
            ));
            let again = close_with(&deployment, &alice, comment.review_id, settings())
                .await
                .expect("closed again, with the agent gone");
            assert_eq!(again.comments, closed.comments);
        })
        .await;
    }
}
