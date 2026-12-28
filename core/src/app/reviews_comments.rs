//! A review's comments: each on a line, or a range of lines, of a file
//! the project changed, see `docs/suggestions/arc-code-reviews.md`, or of
//! a file of one of its plans, see `docs/suggestions/arc-plans.md`. An
//! online table, as reviews are: the server holds it, so a device sends
//! each write to it at once.
//!
//! A new comment goes into the person's draft review in the project, of
//! its code or of the plan, made with their first comment there. The
//! server reads the line's text, and for the code the worktree's commit,
//! as the event is applied, so the comment can follow its line later. A draft's comments are edited and deleted; a
//! submitted review's comments are only resolved.

use std::path::Path;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::agents::AgentSettings;
use crate::app::artifacts;
use crate::app::plans;
use crate::app::projects;
use crate::app::reviews::{self, GIT_REFUSAL, ReviewError, refused};
use crate::data::app_events::{self, Conflicts, Event, EventKind, Fields};
use crate::data::app_projects::{self, ProjectStatus};
use crate::data::app_reviews::{self, AcceptedReview, Review};
use crate::data::app_reviews_comments::{self, AcceptedReviewComment, ReviewComment, TABLE};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::helpers::json;
use crate::services::git_diffs::{self, ChangedPathStatus, FileContents};
use crate::sync::TableRow;
use crate::sync::event_table::{EventTable, Mode, Owner};
use crate::sync::events::{self, Answer, AnswerStatus};
use crate::sync::online_reads;
use crate::sync::online_writes;
use crate::sync::synced_table::TableError;

/// The fields an event may set when it creates a comment: `plan` for a
/// comment on a plan's file, whose path is from the plan's folder. The
/// server sets its review, the line's text and the commit.
const CREATE_FIELDS: &[&str] = &["project_id", "plan", "path", "line", "end_line", "body"];
/// The fields an event may change: the body and a delete in a draft,
/// the resolve once submitted.
const UPDATE_FIELDS: &[&str] = &["body", "resolved_at", "deleted_at"];

/// What a new comment says and where. No `end_line` is a comment on
/// `line` alone. With `plan`, the path is a file of that plan, from its
/// folder, and the comment goes into the user's draft review of the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewCommentNew {
    #[serde(default)]
    pub plan: Option<String>,
    pub path: String,
    pub line: i32,
    #[serde(default)]
    pub end_line: Option<i32>,
    pub body: String,
}

/// Writes a new comment of the user's on the project's code, in their
/// draft review there, made when they have none.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    new: &ReviewCommentNew,
) -> Result<ReviewComment, ReviewError> {
    let body = app_reviews_comments::checked_body(&new.body)?;
    let event = Event::create(
        TABLE,
        Uuid::now_v7(),
        json::object_fields(json!({
            "project_id": project_id,
            "plan": new.plan,
            "path": new.path.trim(),
            "line": new.line,
            "end_line": new.end_line.unwrap_or(new.line),
            "body": body,
        })),
        now(),
    );
    written(deployment, user, event).await?.comment()
}

/// The comment, if the user sees its review.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<ReviewComment, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/reviews_comments/{id}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let comment = app_reviews_comments::get_visible(&mut tx, user.id, id).await?;
    tx.commit().await?;
    comment.ok_or(ReviewError::CommentNotFound { id })
}

/// Writes a new body over the user's comment, in a draft review.
pub async fn update(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    body: &str,
) -> Result<ReviewComment, ReviewError> {
    let body = app_reviews_comments::checked_body(body)?;
    let comment = get(deployment, user, id).await?;
    if comment.body == body {
        return Ok(comment);
    }
    let event = changed_event(
        &comment,
        json!({ "body": comment.body }),
        json!({ "body": body }),
    );
    written(deployment, user, event).await?.comment()
}

/// Deletes the user's comment from a draft review, a soft delete.
pub async fn delete(deployment: &Deployment, user: &User, id: Uuid) -> Result<(), ReviewError> {
    let comment = get(deployment, user, id).await?;
    let event = changed_event(
        &comment,
        json!({ "deleted_at": null }),
        json!({ "deleted_at": now() }),
    );
    written(deployment, user, event).await?.checked()
}

/// Marks the user's comment resolved, or not resolved again, once its
/// review was submitted. Resolving the last comment of the user's plan
/// review stops its agent.
pub async fn resolve(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    resolved: bool,
) -> Result<ReviewComment, ReviewError> {
    resolve_with(deployment, user, id, resolved, None).await
}

/// `resolve`, with the terminal settings given, or detected on the
/// server when none are.
pub(crate) async fn resolve_with(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    resolved: bool,
    settings: Option<AgentSettings>,
) -> Result<ReviewComment, ReviewError> {
    let comment = get(deployment, user, id).await?;
    if comment.resolved_at.is_some() == resolved {
        return Ok(comment);
    }
    let resolved_at = resolved.then(now);
    let event = changed_event(
        &comment,
        json!({ "resolved_at": comment.resolved_at }),
        json!({ "resolved_at": resolved_at }),
    );
    let changed = written(deployment, user, event).await?.comment()?;
    if resolved {
        reviews::stop_plan_agent_when_resolved(deployment, user, comment.review_id, settings)
            .await?;
    }
    Ok(changed)
}

/// The event that changes the comment from `base` to `changes`.
fn changed_event(comment: &ReviewComment, base: Value, changes: Value) -> Event {
    Event::update(
        TABLE,
        comment.id,
        comment.version,
        json::object_fields(base),
        json::object_fields(changes),
        now(),
    )
}

/// The event written: sent to the server from a device, applied here on
/// the server.
async fn written(
    deployment: &Deployment,
    user: &User,
    event: Event,
) -> Result<Written, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let row = online_writes::send(deployment, user, event).await?;
        let comment = row.map(|row| serde_json::from_value(row.row)).transpose()?;
        return Ok(Written {
            answer: None,
            comment,
        });
    }
    let mut tx = deployment.begin().await?;
    let applied = apply_in(&mut tx, deployment.role, user, &event).await?;
    tx.commit().await?;
    Ok(Written {
        answer: Some(applied.answer),
        comment: applied.comment,
    })
}

/// A write's outcome: the answer when it was applied here, as a sent
/// one's refusal is already the error, and the comment as it now
/// stands, none once deleted.
struct Written {
    answer: Option<Answer>,
    comment: Option<ReviewComment>,
}

impl Written {
    /// The comment written, unless the answer refused it.
    fn comment(self) -> Result<ReviewComment, ReviewError> {
        self.checked()?;
        self.comment
            .ok_or_else(|| ReviewError::Invalid("no comment in the answer".to_string()))
    }

    /// Nothing, unless the answer refused the write.
    fn checked(&self) -> Result<(), ReviewError> {
        let Some(answer) = &self.answer else {
            return Ok(());
        };
        match answer.status {
            AnswerStatus::Applied | AnswerStatus::Conflict => Ok(()),
            AnswerStatus::Rejected => Err(refused(
                answer
                    .reason
                    .clone()
                    .unwrap_or_else(|| "rejected".to_string()),
            )),
        }
    }
}

/// The comment as it travels on the wire.
pub fn table_row(comment: &ReviewComment) -> Result<TableRow, ReviewError> {
    Ok(TableRow {
        table: TABLE.to_string(),
        row: serde_json::to_value(comment)?,
    })
}

/// An event applied: the answer, and the comment as it now stands.
struct Applied {
    answer: Answer,
    comment: Option<ReviewComment>,
}

/// Applies the event in the transaction, on the server, and records the
/// answer. A device holds no comments, so applies none.
async fn apply_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
) -> Result<Applied, ReviewError> {
    if role == Role::Device {
        return rejected(event, "online_only", None);
    }
    if let Some(recorded) = app_events::get(tx, event.id).await? {
        let comment = app_reviews_comments::get(tx, event.row_id).await?;
        let server = comment.as_ref().map(table_row).transpose()?;
        return Ok(Applied {
            answer: recorded.answer(server),
            comment,
        });
    }
    match event.kind {
        EventKind::Create => created_in(tx, role, user, event).await,
        EventKind::Update => updated_in(tx, role, user, event).await,
    }
}

/// Applies a create: the project must be active and seen by the user,
/// and the file one it changed, or a file of the plan, with the line in
/// it. The comment goes into the user's draft review of the code or the
/// plan, made here when they have none.
async fn created_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
) -> Result<Applied, ReviewError> {
    if let Some(reason) = events::not_editable(&event.changes, CREATE_FIELDS) {
        return rejected(event, reason, None);
    }
    if let Some(existing) = app_reviews_comments::get(tx, event.row_id).await? {
        return rejected(event, "exists", Some(existing));
    }
    let plan = match event.changes.get("plan") {
        None | Some(Value::Null) => None,
        Some(Value::String(plan)) => Some(plan.clone()),
        Some(_) => return rejected(event, "invalid: a plan is its folder's name", None),
    };
    let mut fields = event.changes.clone();
    fields.remove("plan");
    let now = now();
    let blank = ReviewComment {
        id: event.row_id,
        review_id: Uuid::nil(),
        project_id: Uuid::nil(),
        user_id: user.id,
        path: String::new(),
        line: 1,
        end_line: 1,
        line_text: String::new(),
        commit_sha: String::new(),
        body: String::new(),
        resolved_at: None,
        inserted_at: event.row_inserted_at(now),
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    let mut comment = match blank
        .with_fields(&fields)
        .and_then(|comment| Ok(AcceptedReviewComment::new(comment)?.into_row()))
    {
        Ok(comment) => comment,
        Err(error) => return rejected(event, format!("invalid: {error}"), None),
    };
    let Some(project) = app_projects::get_visible(tx, user.id, comment.project_id).await? else {
        return rejected(event, "project_not_found", None);
    };
    if project.status != ProjectStatus::Active {
        return rejected(event, "project_not_active", None);
    }
    let found = match &plan {
        Some(plan) => Ok(plan_line(
            &project.artifacts_directory,
            plan,
            &comment.path,
            comment.line,
        )
        .await),
        None => {
            let worktree = Path::new(&project.worktree_path);
            line_and_commit(worktree, &project.base_branch, &comment.path, comment.line).await
        }
    };
    match found {
        Ok(LineFound::Found { text, commit }) => {
            comment.line_text = text;
            comment.commit_sha = commit;
        }
        Ok(LineFound::PathNotChanged) => return rejected(event, "path_not_changed", None),
        Ok(LineFound::PlanFileMissing) => return rejected(event, "plan_file_missing", None),
        Ok(LineFound::LineMissing) => {
            return rejected(event, format!("line_missing: {}", comment.line), None);
        }
        Err(error) => return rejected(event, format!("{GIT_REFUSAL}{error}"), None),
    }
    let review = draft_review_in(tx, role, user, project.id, plan.as_deref()).await?;
    comment.review_id = review.id;
    let comment =
        app_reviews_comments::create(tx, role, AcceptedReviewComment::new(comment)?).await?;
    finish(tx, user, event, Conflicts::new(), Some(comment)).await
}

/// What `line_and_commit` or `plan_line` found.
enum LineFound {
    Found { text: String, commit: String },
    PathNotChanged,
    PlanFileMissing,
    LineMissing,
}

/// The line's text in the file at `path` of the plan, with no commit,
/// when the plan has the file.
async fn plan_line(artifacts_directory: &str, plan: &str, path: &str, line: i32) -> LineFound {
    let Ok(folder) = plans::folder_in(artifacts_directory, plan) else {
        return LineFound::PlanFileMissing;
    };
    let Ok(file) = artifacts::file_in(&folder, path) else {
        return LineFound::PlanFileMissing;
    };
    let Ok(text) = tokio::fs::read_to_string(&file).await else {
        return LineFound::PlanFileMissing;
    };
    let index = usize::try_from(line - 1).unwrap_or(usize::MAX);
    match text.lines().nth(index) {
        Some(line_text) => LineFound::Found {
            text: line_text.to_string(),
            commit: String::new(),
        },
        None => LineFound::LineMissing,
    }
}

/// The line's text in the working tree and the worktree's commit, when
/// the file is one the branch changed and still has.
async fn line_and_commit(
    worktree: &Path,
    base_branch: &str,
    path: &str,
    line: i32,
) -> Result<LineFound, git_diffs::GitDiffError> {
    let base_commit = git_diffs::merge_base(worktree, base_branch).await?;
    let changed = git_diffs::changed_paths(worktree, &base_commit).await?;
    let is_changed = changed
        .iter()
        .any(|changed| changed.path == path && changed.status != ChangedPathStatus::Removed);
    if !is_changed {
        return Ok(LineFound::PathNotChanged);
    }
    let FileContents::Text(text) = git_diffs::file_in_working_tree(worktree, path).await? else {
        return Ok(LineFound::PathNotChanged);
    };
    let index = usize::try_from(line - 1).unwrap_or(usize::MAX);
    let Some(line_text) = text.lines().nth(index) else {
        return Ok(LineFound::LineMissing);
    };
    Ok(LineFound::Found {
        text: line_text.to_string(),
        commit: git_diffs::head_commit(worktree).await?,
    })
}

/// The user's draft review of the project's code, or of its plan `plan`,
/// made when they have none.
async fn draft_review_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    project_id: Uuid,
    plan: Option<&str>,
) -> Result<Review, ReviewError> {
    let draft = match plan {
        Some(plan) => app_reviews::get_plan_draft(tx, user.id, project_id, plan).await?,
        None => app_reviews::get_draft(tx, user.id, project_id).await?,
    };
    if let Some(draft) = draft {
        return Ok(draft);
    }
    let now = now();
    let review = Review {
        id: Uuid::now_v7(),
        project_id,
        user_id: user.id,
        number: app_reviews::next_number(tx, project_id).await?,
        note: String::new(),
        plan: plan.map(str::to_string),
        agent_id: None,
        submitted_at: None,
        inserted_at: now,
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    Ok(app_reviews::create(tx, role, AcceptedReview::new(review)?).await?)
}

/// Applies an update: the comment must be the user's own. A draft's
/// comment takes a new body or a delete; a submitted review's takes a
/// resolve.
async fn updated_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
) -> Result<Applied, ReviewError> {
    if let Some(reason) = events::not_editable(&event.changes, UPDATE_FIELDS) {
        let comment = app_reviews_comments::get(tx, event.row_id).await?;
        return rejected(event, reason, comment);
    }
    let Some(comment) = app_reviews_comments::get_visible(tx, user.id, event.row_id).await? else {
        return rejected(event, "unknown_comment", None);
    };
    if comment.user_id != user.id {
        return rejected(event, "not_owner", Some(comment));
    }
    let Some(review) = app_reviews::get(tx, comment.review_id).await? else {
        return rejected(event, "unknown_comment", None);
    };
    let resolving = event.changes.contains_key("resolved_at");
    let editing = event.changes.contains_key("body") || event.changes.contains_key("deleted_at");
    if editing && review.submitted_at.is_some() {
        return rejected(event, "review_submitted", Some(comment));
    }
    if resolving && review.submitted_at.is_none() {
        return rejected(event, "review_not_submitted", Some(comment));
    }
    let (changes, conflicts) = events::merge(
        &comment.fields(UPDATE_FIELDS)?,
        comment.version,
        event.base_version,
        &event.base,
        &event.changes,
    );
    if changes.is_empty() {
        return finish(tx, user, event, conflicts, Some(comment)).await;
    }
    let mut updated = match comment.with_fields(&changes) {
        Ok(updated) => updated,
        Err(error) => return rejected(event, format!("invalid: {error}"), Some(comment)),
    };
    updated.updated_at = now();
    updated.version += 1;
    let updated = match AcceptedReviewComment::new(updated) {
        Ok(updated) => updated,
        Err(error) => return rejected(event, format!("invalid: {error}"), Some(comment)),
    };
    let updated = app_reviews_comments::update(tx, role, updated).await?;
    // A deleted comment is answered with no row, as nobody sees it
    let updated = updated.deleted_at.is_none().then_some(updated);
    finish(tx, user, event, conflicts, updated).await
}

/// Answers an applied event and records it.
async fn finish(
    tx: &mut Transaction,
    user: &User,
    event: &Event,
    conflicts: Conflicts,
    comment: Option<ReviewComment>,
) -> Result<Applied, ReviewError> {
    let answer = match &comment {
        Some(comment) => Answer::applied(event.id, comment.version, conflicts, table_row(comment)?),
        None => Answer {
            id: event.id,
            status: AnswerStatus::Applied,
            version: None,
            conflicts,
            reason: None,
            server: None,
        },
    };
    events::record(tx, user.id, event, &answer).await?;
    Ok(Applied { answer, comment })
}

fn rejected(
    event: &Event,
    reason: impl Into<String>,
    comment: Option<ReviewComment>,
) -> Result<Applied, ReviewError> {
    let server = comment.as_ref().map(table_row).transpose()?;
    Ok(Applied {
        answer: Answer::rejected(event.id, reason, server),
        comment,
    })
}

impl ReviewComment {
    /// The named fields as they travel on the wire.
    fn fields(&self, names: &[&str]) -> Result<Fields, ReviewError> {
        let mut all = json::object_fields(serde_json::to_value(self)?);
        all.retain(|name, _| names.contains(&name.as_str()));
        Ok(all)
    }

    /// The comment with the fields written over it, not yet checked.
    fn with_fields(&self, changes: &Fields) -> Result<ReviewComment, ReviewError> {
        let mut all = json::object_fields(serde_json::to_value(self)?);
        for (name, value) in changes {
            all.insert(name.clone(), value.clone());
        }
        Ok(serde_json::from_value(Value::Object(all))?)
    }
}

/// Review comments as an online table, see `online_tables`.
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
        Owner::Communities
    }

    async fn apply_in(
        &self,
        tx: &mut Transaction,
        role: Role,
        user: &User,
        event: &Event,
    ) -> Result<Answer, TableError> {
        Ok(apply_in(tx, role, user, event).await?.answer)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::agents::tests::project_in;
    use crate::app::posts::tests::user;
    use crate::app::{reviews, users};
    use crate::data::app_projects::Project;
    use crate::database::{Database, with_each_database};
    use crate::services::git_diffs::tests::git;
    use crate::services::web_server::{InProcess, OnlineRequests, WebServer};
    use crate::sync::tests::{device_of, user_with_token};
    use crate::sync::{self, SyncError};

    /// The server in this process with the routes a device reads reviews
    /// and comments at, as the web server answers them.
    struct ServerWithReviewRoutes(Deployment);

    #[async_trait]
    impl OnlineRequests for ServerWithReviewRoutes {
        async fn push(
            &self,
            token: &str,
            request: sync::PushRequest,
        ) -> Result<sync::PushResponse, SyncError> {
            OnlineRequests::push(&self.0, token, request).await
        }

        async fn get(&self, token: &str, path: &str) -> Result<Value, SyncError> {
            let server = &self.0;
            let user = users::get_by_token(server, token)
                .await
                .map_err(|_| SyncError::Unauthorized)?;
            let refused = |error: ReviewError| SyncError::Refused(error.to_string());
            let id = |part: &str| {
                Uuid::parse_str(part).map_err(|error| SyncError::Malformed(error.to_string()))
            };
            let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let answer = match parts.as_slice() {
                ["api", "projects", project_id, "reviews"] => serde_json::to_value(
                    reviews::list(server, &user, id(project_id)?)
                        .await
                        .map_err(refused)?,
                ),
                ["api", "reviews_comments", comment_id] => serde_json::to_value(
                    get(server, &user, id(comment_id)?).await.map_err(refused)?,
                ),
                _ => return Err(SyncError::Transport(format!("no route {path}"))),
            };
            answer.map_err(|error| SyncError::Malformed(error.to_string()))
        }
    }

    fn server(database: Database) -> Deployment {
        Deployment::new(database, Role::Server)
    }

    /// A project whose worktree changed `src/prompts.rs`, three lines.
    pub(crate) async fn changed_project(
        deployment: &Deployment,
        alice: &User,
        folder: &Path,
    ) -> Project {
        let project = project_in(deployment, alice, folder).await;
        let worktree = Path::new(&project.worktree_path);
        std::fs::create_dir_all(worktree.join("src")).expect("a folder");
        std::fs::write(
            worktree.join("src/prompts.rs"),
            "fn create() {\n    let text = prompt.trim();\n}\n",
        )
        .expect("written");
        project
    }

    pub(crate) fn new_comment(line: i32, body: &str) -> ReviewCommentNew {
        ReviewCommentNew {
            plan: None,
            path: "src/prompts.rs".to_string(),
            line,
            end_line: None,
            body: body.to_string(),
        }
    }

    #[tokio::test]
    async fn reviews_comments_create_goes_into_one_draft_review() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let head = git(Path::new(&project.worktree_path), &["rev-parse", "HEAD"]).await;

            let first = create(
                &deployment,
                &alice,
                project.id,
                &new_comment(2, " Why trim? "),
            )
            .await
            .expect("a comment");
            let second = create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                .await
                .expect("another");

            assert_eq!(first.body, "Why trim?");
            assert_eq!(first.line_text, "    let text = prompt.trim();");
            assert_eq!(first.end_line, 2);
            assert_eq!(first.commit_sha, head.trim());
            assert_eq!(first.review_id, second.review_id);
            let listed = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].review.number, 1);
            assert_eq!(listed[0].review.submitted_at, None);
            assert_eq!(listed[0].comments, vec![second, first]);
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_comments_create_refuses_an_unchanged_file_a_missing_line_and_a_stranger() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;

            let unchanged = ReviewCommentNew {
                plan: None,
                path: "README.md".to_string(),
                ..new_comment(1, "Hm")
            };
            let error = create(&deployment, &alice, project.id, &unchanged).await;
            assert!(matches!(error, Err(ReviewError::PathNotChanged)));
            let missing = create(&deployment, &alice, project.id, &new_comment(9, "Hm")).await;
            assert!(matches!(missing, Err(ReviewError::LineMissing(9))));
            let outside = ReviewCommentNew {
                plan: None,
                path: "../secrets.txt".to_string(),
                ..new_comment(1, "Hm")
            };
            let error = create(&deployment, &alice, project.id, &outside).await;
            assert!(matches!(error, Err(ReviewError::Invalid(_))));
            let stranger = create(&deployment, &bob, project.id, &new_comment(1, "Hm")).await;
            assert!(matches!(stranger, Err(ReviewError::ProjectNotFound)));
            let listed = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert!(listed.is_empty());
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_comments_update_and_delete_in_a_draft_and_no_resolve_yet() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let comment = create(&deployment, &alice, project.id, &new_comment(2, "Why?"))
                .await
                .expect("a comment");

            let updated = update(&deployment, &alice, comment.id, "Why trim here?")
                .await
                .expect("updated");
            assert_eq!(updated.body, "Why trim here?");
            assert_eq!(updated.version, comment.version + 1);
            let resolved = resolve(&deployment, &alice, comment.id, true).await;
            assert!(matches!(resolved, Err(ReviewError::ReviewNotSubmitted)));
            let stranger = delete(&deployment, &bob, comment.id).await;
            assert!(matches!(stranger, Err(ReviewError::CommentNotFound { .. })));

            delete(&deployment, &alice, comment.id)
                .await
                .expect("deleted");
            let listed = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(listed.len(), 1, "the draft stays, for the next comment");
            assert!(listed[0].comments.is_empty());
            let again = create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                .await
                .expect("a comment");
            assert_eq!(again.review_id, listed[0].review.id);
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_comments_on_a_device_are_asked_of_the_server() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let server = server(database);
            let (alice, token) = user_with_token(&server, "alice@example.com").await;
            let project = changed_project(&server, &alice, folder.path()).await;
            let device = device_of(&alice, &token)
                .await
                .with_web_server(WebServer::new(ServerWithReviewRoutes(server.clone())));
            sync::run(&device, &InProcess { server: &server })
                .await
                .expect("a sync");

            let comment = create(&device, &alice, project.id, &new_comment(2, "Why?"))
                .await
                .expect("sent to the server");
            let updated = update(&device, &alice, comment.id, "Why trim?")
                .await
                .expect("updated");
            assert_eq!(updated.body, "Why trim?");
            let listed = reviews::list(&device, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(
                listed,
                reviews::list(&server, &alice, project.id)
                    .await
                    .expect("listed")
            );
            assert_eq!(listed[0].comments, vec![updated]);
            delete(&device, &alice, comment.id).await.expect("deleted");
            let listed = reviews::list(&server, &alice, project.id)
                .await
                .expect("listed");
            assert!(listed[0].comments.is_empty());
            assert_eq!(sync::status(&device).await.expect("status").pending, 0);
        })
        .await;
    }

    #[tokio::test]
    async fn reviews_comments_on_a_plan_go_into_the_plan_s_own_draft() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let plan_folder = Path::new(&project.artifacts_directory).join("plans/plans-in-arc");
            std::fs::create_dir_all(plan_folder.join("questions")).expect("folders");
            std::fs::write(
                plan_folder.join("plan.md"),
                "# Plans in Arc\n\n- [ ] Where does a → open? [→](questions/05.md)\n",
            )
            .expect("written");
            std::fs::write(
                plan_folder.join("questions/05.md"),
                "# Where does a → open?\n\nInline or wide?\n",
            )
            .expect("written");
            let on_plan = |path: &str, line: i32, body: &str| ReviewCommentNew {
                plan: Some("plans-in-arc".to_string()),
                path: path.to_string(),
                line,
                end_line: None,
                body: body.to_string(),
            };

            let code = create(&deployment, &alice, project.id, &new_comment(1, "Name?"))
                .await
                .expect("a comment on the code");
            let first = create(
                &deployment,
                &alice,
                project.id,
                &on_plan("plan.md", 3, "Wide, I think"),
            )
            .await
            .expect("a comment on plan.md");
            let second = create(
                &deployment,
                &alice,
                project.id,
                &on_plan("questions/05.md", 3, "Both?"),
            )
            .await
            .expect("a comment on a file of the plan");

            assert_eq!(
                first.line_text,
                "- [ ] Where does a → open? [→](questions/05.md)"
            );
            assert_eq!(first.commit_sha, "");
            assert_eq!(first.review_id, second.review_id);
            assert_ne!(first.review_id, code.review_id);
            let missing = create(
                &deployment,
                &alice,
                project.id,
                &on_plan("questions/06.md", 1, "?"),
            )
            .await;
            assert!(matches!(missing, Err(ReviewError::PlanFileMissing)));
            let outside = create(
                &deployment,
                &alice,
                project.id,
                &on_plan("../plan.md", 1, "?"),
            )
            .await;
            assert!(matches!(outside, Err(ReviewError::Invalid(_))));
            let past_the_end =
                create(&deployment, &alice, project.id, &on_plan("plan.md", 9, "?")).await;
            assert!(matches!(past_the_end, Err(ReviewError::LineMissing(9))));

            let code_reviews = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(code_reviews.len(), 1);
            assert_eq!(code_reviews[0].comments, vec![code]);
            let plan_reviews =
                reviews::list_in_plan(&deployment, &alice, project.id, "plans-in-arc")
                    .await
                    .expect("listed");
            assert_eq!(plan_reviews.len(), 1);
            let review = &plan_reviews[0];
            assert_eq!(review.review.plan.as_deref(), Some("plans-in-arc"));
            assert_eq!(review.review.number, 2);
            assert_eq!(review.comments, vec![first, second]);
            assert_eq!(review.places.len(), 2);
            assert!(
                reviews::list_in_plan(&deployment, &alice, project.id, "other")
                    .await
                    .expect("listed")
                    .is_empty()
            );

            let prompt =
                reviews::prompt_for(&project, &review.review, "Quick ones", &review.comments).await;
            assert!(
                prompt.contains("This is Review 2 of the plan `plans-in-arc`"),
                "{prompt}"
            );
            assert!(prompt.contains("\nQuick ones\n"), "{prompt}");
            assert!(
                prompt.contains("## 1. plan.md:3\n\n```\n- [ ] Where does a → open?"),
                "{prompt}"
            );
            assert!(
                prompt.contains("## 2. questions/05.md:3\n\n```\nInline or wide?\n```\n\nBoth?\n"),
                "{prompt}"
            );
            assert!(!prompt.contains("(at "), "no commit for a plan's lines");
        })
        .await;
    }
}
