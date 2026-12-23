//! What a person sends a review's agent after submitting the review: a
//! reply under one of its comments, or a message about the whole review,
//! see `docs/suggestions/arc-code-reviews.md`. An online table, as
//! reviews are. Applied on the server, the message is typed into the
//! agent's terminal as a prompt: a reply as `On 2 (path:line): …`, so the
//! agent knows which comment it is about, and so its answer is found
//! again in the transcript, see `app::reviews_answers`. A reply that
//! asks again about a line that moved or changed (`follow_line`) moves
//! its comment to the line as it is now first, see `app::reviews_places`.

use std::path::Path;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::agents::AgentSettings;
use crate::app::agents_prompts::{self, PromptNew};
use crate::app::projects;
use crate::app::reviews::{ReviewError, refused};
use crate::app::reviews_places::{self, ReviewCommentPlaceState};
use crate::data::app_agents;
use crate::data::app_events::{self, Conflicts, Event, EventKind, Fields};
use crate::data::app_projects;
use crate::data::app_reviews::{self, Review};
use crate::data::app_reviews_comments::{self, AcceptedReviewComment, ReviewComment};
use crate::data::app_reviews_messages::{self, AcceptedReviewMessage, ReviewMessage, TABLE};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::helpers::json;
use crate::services::git_diffs;
use crate::sync::TableRow;
use crate::sync::event_table::{EventTable, Mode, Owner};
use crate::sync::events::{self, Answer, AnswerStatus};
use crate::sync::online_writes;
use crate::sync::synced_table::TableError;

/// The fields an event may set when it creates a message. The server
/// writes the prompt.
const CREATE_FIELDS: &[&str] = &["review_id", "comment_id", "body", "follow_line"];
/// Where a refusal from the agent's terminal starts its reason.
const TERMINAL_REFUSAL: &str = "terminal: ";

/// What a new message says, and the comment it replies to, if any.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewMessageNew {
    #[serde(default)]
    pub comment_id: Option<Uuid>,
    pub body: String,
    /// For a reply: move the comment to where its line is now, when the
    /// line moved or changed, before asking.
    #[serde(default)]
    pub follow_line: bool,
}

/// Sends the message to the review's agent, typed into its terminal on
/// the server's machine, and keeps it.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    review_id: Uuid,
    new: &ReviewMessageNew,
) -> Result<ReviewMessage, ReviewError> {
    create_with(deployment, user, review_id, new, None).await
}

/// `create`, with the terminal settings given, or detected on the server
/// when none are.
pub(crate) async fn create_with(
    deployment: &Deployment,
    user: &User,
    review_id: Uuid,
    new: &ReviewMessageNew,
    settings: Option<AgentSettings>,
) -> Result<ReviewMessage, ReviewError> {
    let body = app_reviews_messages::checked_body(&new.body)
        .map_err(|error| ReviewError::Invalid(error.to_string()))?;
    let event = Event::create(
        TABLE,
        Uuid::now_v7(),
        json::object_fields(json!({
            "review_id": review_id,
            "comment_id": new.comment_id,
            "body": body,
            "follow_line": new.follow_line,
        })),
        now(),
    );
    if projects::asks_the_server(deployment).await? {
        let row = online_writes::send(deployment, user, event).await?;
        let row =
            row.ok_or_else(|| ReviewError::Invalid("no message in the answer".to_string()))?;
        return Ok(serde_json::from_value(row.row)?);
    }
    let settings = match settings {
        Some(settings) => settings,
        None => AgentSettings::detected().await.clone(),
    };
    let mut tx = deployment.begin().await?;
    let (answer, message) = apply_in(&mut tx, deployment.role, user, &event, &settings).await?;
    tx.commit().await?;
    if answer.status == AnswerStatus::Rejected {
        return Err(refused(
            answer.reason.unwrap_or_else(|| "rejected".to_string()),
        ));
    }
    message.ok_or_else(|| ReviewError::Invalid("no message in the answer".to_string()))
}

/// The message as it travels on the wire.
pub fn table_row(message: &ReviewMessage) -> Result<TableRow, ReviewError> {
    Ok(TableRow {
        table: TABLE.to_string(),
        row: serde_json::to_value(message)?,
    })
}

/// What Arc types into the agent's terminal for a reply to the
/// comment, numbered as the review's prompt numbered it.
pub(crate) fn reply_prompt(number: usize, comment: &ReviewComment, body: &str) -> String {
    let lines = if comment.end_line > comment.line {
        format!("{}-{}", comment.line, comment.end_line)
    } else {
        comment.line.to_string()
    };
    format!("On {number} ({}:{lines}): {body}", comment.path)
}

/// Applies a create, the one write a message takes: the review must be
/// one the user sent, with its agent, and the comment one of its own.
/// Types the prompt into the agent's terminal, then writes the row.
async fn apply_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
) -> Result<(Answer, Option<ReviewMessage>), ReviewError> {
    if role == Role::Device {
        return rejected(event, "online_only");
    }
    if let Some(recorded) = app_events::get(tx, event.id).await? {
        let message = app_reviews_messages::get(tx, event.row_id).await?;
        let server = message.as_ref().map(table_row).transpose()?;
        return Ok((recorded.answer(server), message));
    }
    if event.kind != EventKind::Create {
        return rejected(event, "not_editable");
    }
    if let Some(reason) = events::not_editable(&event.changes, CREATE_FIELDS) {
        return rejected(event, reason);
    }
    if app_reviews_messages::get(tx, event.row_id).await?.is_some() {
        return rejected(event, "exists");
    }
    let now = now();
    let blank = ReviewMessage {
        id: event.row_id,
        review_id: Uuid::nil(),
        comment_id: None,
        user_id: user.id,
        body: String::new(),
        prompt: String::new(),
        inserted_at: event.row_inserted_at(now),
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    let mut message = match blank.with_fields(&event.changes).and_then(|message| {
        AcceptedReviewMessage::new(message)
            .map(AcceptedReviewMessage::into_row)
            .map_err(|error| ReviewError::Invalid(error.to_string()))
    }) {
        Ok(message) => message,
        Err(error) => return rejected(event, format!("invalid: {error}")),
    };
    let Some(review) = app_reviews::get_visible(tx, user.id, message.review_id).await? else {
        return rejected(event, "not_found");
    };
    if review.user_id != user.id {
        return rejected(event, "not_owner");
    }
    let Some(agent_id) = review.agent_id.filter(|_| review.submitted_at.is_some()) else {
        return rejected(event, "review_not_submitted");
    };
    message.prompt = match message.comment_id {
        Some(comment_id) => {
            let comments = app_reviews_comments::list_in_review(tx, review.id).await?;
            let Some(index) = comments.iter().position(|comment| comment.id == comment_id) else {
                return rejected(event, "unknown_comment");
            };
            let following = event.changes.get("follow_line").and_then(Value::as_bool) == Some(true);
            let comment = if following {
                followed(tx, role, &review, &comments[index]).await?
            } else {
                comments[index].clone()
            };
            reply_prompt(index + 1, &comment, &message.body)
        }
        None => message.body.clone(),
    };
    let Some(agent) = app_agents::get_visible(tx, user.id, agent_id).await? else {
        return rejected(event, "invalid: the review's agent was stopped");
    };
    let prompt = PromptNew {
        prompt: message.prompt.clone(),
    };
    if let Err(error) = agents_prompts::create_for(&agent, settings, &prompt).await {
        return rejected(event, format!("{TERMINAL_REFUSAL}{error}"));
    }
    let message = app_reviews_messages::create(
        tx,
        role,
        AcceptedReviewMessage::new(message)
            .map_err(|error| ReviewError::Invalid(error.to_string()))?,
    )
    .await?;
    let answer = Answer::applied(
        event.id,
        message.version,
        Conflicts::new(),
        table_row(&message)?,
    );
    events::record(tx, user.id, event, &answer).await?;
    Ok((answer, Some(message)))
}

/// The comment moved to where its line is now in the project's
/// worktree, at its commit now, when the line moved or changed; else as
/// it is.
async fn followed(
    tx: &mut Transaction,
    role: Role,
    review: &Review,
    comment: &ReviewComment,
) -> Result<ReviewComment, ReviewError> {
    let Some(project) = app_projects::get(tx, review.project_id).await? else {
        return Ok(comment.clone());
    };
    let worktree = Path::new(&project.worktree_path);
    let Some(place) = reviews_places::list_in(worktree, std::slice::from_ref(comment))
        .await
        .pop()
    else {
        return Ok(comment.clone());
    };
    if !matches!(
        place.state,
        ReviewCommentPlaceState::Moved | ReviewCommentPlaceState::Changed
    ) {
        return Ok(comment.clone());
    }
    let moved = ReviewComment {
        line: place.line,
        end_line: place.end_line,
        line_text: place.line_text,
        commit_sha: git_diffs::head_commit(worktree).await?,
        updated_at: now(),
        version: comment.version + 1,
        ..comment.clone()
    };
    Ok(app_reviews_comments::update_place(tx, role, AcceptedReviewComment::new(moved)?).await?)
}

fn rejected(
    event: &Event,
    reason: impl Into<String>,
) -> Result<(Answer, Option<ReviewMessage>), ReviewError> {
    Ok((Answer::rejected(event.id, reason, None), None))
}

impl ReviewMessage {
    /// The message with the fields written over it, not yet checked.
    fn with_fields(&self, changes: &Fields) -> Result<ReviewMessage, ReviewError> {
        let mut all = json::object_fields(serde_json::to_value(self)?);
        for (name, value) in changes {
            all.insert(name.clone(), value.clone());
        }
        Ok(serde_json::from_value(Value::Object(all))?)
    }
}

/// Review messages as an online table, see `online_tables`.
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
        let settings = AgentSettings::detected().await;
        Ok(apply_in(tx, role, user, event, settings).await?.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents_prompts::tests::settings_with_cat_as_claude;
    use crate::app::posts::tests::user;
    use crate::app::reviews::{self, ReviewSubmit};
    use crate::app::reviews_comments::{self, tests::changed_project, tests::new_comment};
    use crate::database::with_each_database;
    use crate::services::tmux::tests::{TestServer, tmux_installed};

    #[tokio::test]
    async fn reviews_messages_create_types_the_reply_into_the_agent_s_terminal() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let programs = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("reviews-messages");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            let project = changed_project(&deployment, &alice, folder.path()).await;
            let settings = settings_with_cat_as_claude(&terminals, programs.path());
            let comment =
                reviews_comments::create(&deployment, &alice, project.id, &new_comment(2, "Why?"))
                    .await
                    .expect("a comment");
            let reply = ReviewMessageNew {
                comment_id: Some(comment.id),
                body: "And tabs?".to_string(),
                follow_line: false,
            };
            let draft = create_with(
                &deployment,
                &alice,
                comment.review_id,
                &reply,
                Some(settings.clone()),
            )
            .await;
            assert!(matches!(draft, Err(ReviewError::ReviewNotSubmitted)));
            let submitted = reviews::submit_with(
                &deployment,
                &alice,
                comment.review_id,
                &ReviewSubmit::default(),
                Some(settings.clone()),
            )
            .await
            .expect("submitted");

            let mut sent = Err(ReviewError::Terminal(String::new()));
            for _ in 0..50 {
                sent = create_with(
                    &deployment,
                    &alice,
                    comment.review_id,
                    &reply,
                    Some(settings.clone()),
                )
                .await;
                if sent.is_ok() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            let message = sent.expect("sent");
            assert_eq!(message.prompt, "On 1 (src/prompts.rs:2): And tabs?");
            let agent = submitted.review.agent_id.expect("an agent");
            let agent = crate::app::agents::get(&deployment, &alice, agent)
                .await
                .expect("the agent");
            let screen = terminals
                .tmux
                .capture_pane_showing(&agent.terminal_session_id, "And tabs?")
                .await;
            assert!(
                screen.contains("On 1 (src/prompts.rs:2): And tabs?"),
                "screen was: {screen}"
            );
            let messages = {
                let mut tx = deployment.begin().await.expect("a transaction");
                app_reviews_messages::list_in_review(&mut tx, comment.review_id)
                    .await
                    .expect("listed")
            };
            assert_eq!(messages, vec![message]);

            // A line added above moves the comment's line down one
            std::fs::write(
                Path::new(&project.worktree_path).join("src/prompts.rs"),
                "// Prompts\nfn create() {\n    let text = prompt.trim();\n}\n",
            )
            .expect("written");
            let listed = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            let place = &listed[0].places[0];
            assert_eq!(
                (place.state, place.line),
                (ReviewCommentPlaceState::Moved, 3)
            );
            let again = ReviewMessageNew {
                body: "Still so?".to_string(),
                follow_line: true,
                ..reply
            };
            let asked = create_with(
                &deployment,
                &alice,
                comment.review_id,
                &again,
                Some(settings),
            )
            .await;
            assert_eq!(
                asked.expect("sent").prompt,
                "On 1 (src/prompts.rs:3): Still so?"
            );
            let listed = reviews::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert_eq!(listed[0].comments[0].line, 3);
            assert_eq!(listed[0].places[0].state, ReviewCommentPlaceState::Same);
        })
        .await;
    }
}
