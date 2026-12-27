//! A review's answers: what its agent said about each comment, read from
//! the agent's transcript on the server's machine and never stored, see
//! "Answers" in `docs/suggestions/arc-code-reviews.md`.
//!
//! The transcript is cut at each prompt. The agent's text after the
//! review's own prompt is cut again at its `## 1`, `## 2` headings, one
//! part per comment; what comes before the first heading, or all of it
//! when there is none, is about the whole review. A prompt Arc typed for
//! a message (`app::reviews_messages`) is found by its text, and the
//! text after it answers that message. Any other prompt, such as one
//! from the agent's page, is about the whole review. A comment is being
//! answered while the last prompt about it has no answer yet and the
//! agent is still at work.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::AgentSettings;
use crate::app::agents_messages;
use crate::app::agents_statuses::AgentStatus;
use crate::app::projects;
use crate::app::reviews::ReviewError;
use crate::data::app_agents;
use crate::data::app_reviews::{self, Review};
use crate::data::app_reviews_comments::{self, ReviewComment};
use crate::data::app_reviews_messages::{self, ReviewMessage};
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::markdown_html::render_markdown_html;
use crate::services::agents::messages::{Message, MessagePart, MessageRole};
use crate::sync::online_reads;

/// One message of a review's conversation: the person's, as they wrote
/// it, or the agent's, with its Markdown as HTML.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewAnswerMessage {
    pub from_agent: bool,
    pub text: String,
    /// The agent's text as HTML, raw HTML left out; none for the person's.
    pub html: Option<String>,
    /// When, as the transcript or the row says it, like
    /// `2026-11-04T19:50:08.854Z`.
    pub at: Option<String>,
}

/// What followed a comment once its review was sent: the agent's answer,
/// then each reply and its answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewCommentAnswers {
    pub comment_id: Uuid,
    pub messages: Vec<ReviewAnswerMessage>,
    /// Whether the agent is still answering the last prompt about it.
    pub answering: bool,
}

/// A sent review's conversation with its agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewAnswers {
    pub review_id: Uuid,
    pub agent_id: Uuid,
    /// One per comment, in the review's order.
    pub comments: Vec<ReviewCommentAnswers>,
    /// What isn't about one comment, oldest first.
    pub general: Vec<ReviewAnswerMessage>,
    pub general_answering: bool,
}

/// The answers of the project's sent reviews of its code the user sees,
/// newest review first: those with a comment not yet resolved.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<Vec<ReviewAnswers>, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/reviews_answers");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let reviews = app_reviews::list_visible_in_project(&mut tx, user.id, project_id).await?;
    tx.commit().await?;
    let mut listed = Vec::new();
    for review in reviews
        .into_iter()
        .filter(|review| review.submitted_at.is_some())
    {
        if let Some(answers) = answers_of(deployment, &review, true).await? {
            listed.push(answers);
        }
    }
    Ok(listed)
}

/// The answers of the sent reviews of the project's plan `plan` the user
/// sees, newest review first: those with a comment not yet resolved.
pub async fn list_in_plan(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    plan: &str,
) -> Result<Vec<ReviewAnswers>, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!(
            "/api/projects/{project_id}/plans/{}/reviews_answers",
            crate::app::artifacts::encoded_segments(plan)
        );
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let reviews = app_reviews::list_visible_in_plan(&mut tx, user.id, project_id, plan).await?;
    tx.commit().await?;
    let mut listed = Vec::new();
    for review in reviews
        .into_iter()
        .filter(|review| review.submitted_at.is_some())
    {
        if let Some(answers) = answers_of(deployment, &review, true).await? {
            listed.push(answers);
        }
    }
    Ok(listed)
}

/// The answers of one sent review the user sees.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    review_id: Uuid,
) -> Result<ReviewAnswers, ReviewError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/reviews/{review_id}/answers");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let review = app_reviews::get_visible(&mut tx, user.id, review_id).await?;
    tx.commit().await?;
    let review = review.ok_or(ReviewError::NotFound { id: review_id })?;
    answers_of(deployment, &review, false)
        .await?
        .ok_or(ReviewError::ReviewNotSubmitted)
}

/// The review's answers, read from its agent's transcript: none for a
/// draft, nor, when `open_only`, for a review whose comments are all
/// resolved.
async fn answers_of(
    deployment: &Deployment,
    review: &Review,
    open_only: bool,
) -> Result<Option<ReviewAnswers>, ReviewError> {
    let Some(agent_id) = review.agent_id.filter(|_| review.submitted_at.is_some()) else {
        return Ok(None);
    };
    let mut tx = deployment.begin().await?;
    let comments = app_reviews_comments::list_in_review(&mut tx, review.id).await?;
    let messages = app_reviews_messages::list_in_review(&mut tx, review.id).await?;
    // The agent may be stopped since; its transcript stays
    let agent = app_agents::get(&mut tx, agent_id).await?;
    tx.commit().await?;
    if open_only && comments.iter().all(|comment| comment.resolved_at.is_some()) {
        return Ok(None);
    }
    let Some(agent) = agent else {
        return Ok(None);
    };
    let listed = agents_messages::list_for(&agent, AgentSettings::detected().await).await?;
    let transcript = listed
        .transcript
        .map(|transcript| transcript.messages)
        .unwrap_or_default();
    Ok(Some(answers_from(
        review,
        agent_id,
        &comments,
        &messages,
        &transcript,
        listed.status.status,
    )))
}

/// One prompt in the transcript, and the agent's text after it.
#[derive(Debug)]
struct Turn {
    prompt: String,
    at: Option<String>,
    answer: Vec<String>,
    answer_at: Option<String>,
}

impl Turn {
    fn answer_text(&self) -> String {
        self.answer.join("\n\n").trim().to_string()
    }
}

/// The transcript cut at each prompt the person sent.
fn turns_of(transcript: &[Message]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    for message in transcript {
        let text = message
            .parts
            .iter()
            .filter_map(|part| match part {
                MessagePart::Text { markdown, .. } if !markdown.trim().is_empty() => {
                    Some(markdown.as_str())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        match message.role {
            MessageRole::User if !text.is_empty() => turns.push(Turn {
                prompt: text,
                at: message.timestamp.clone(),
                answer: Vec::new(),
                answer_at: None,
            }),
            MessageRole::Assistant if !text.is_empty() => {
                if let Some(turn) = turns.last_mut() {
                    turn.answer.push(text);
                    turn.answer_at = message.timestamp.clone().or(turn.answer_at.take());
                }
            }
            _ => {}
        }
    }
    turns
}

/// When a transcript line or row says it was: the earliest time when it
/// says nothing readable.
fn time_of(at: Option<&str>) -> DateTime<Utc> {
    at.and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        .map_or(DateTime::<Utc>::MIN_UTC, |at| at.with_timezone(&Utc))
}

/// The text with its runs of white space made one space, to compare a
/// prompt Arc typed with the one the transcript kept.
fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The number of a `## 3` heading line, any level from `#` to `###`,
/// with `.`, `)` or `:` after the number allowed.
fn heading_number(line: &str) -> Option<usize> {
    let rest = line.trim_start();
    let hashes = rest
        .chars()
        .take_while(|&character| character == '#')
        .count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    let rest = rest[hashes..].trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let after = rest[digits.len()..].chars().next();
    if after.is_some_and(|character| !matches!(character, '.' | ')' | ':' | ' ')) {
        return None;
    }
    digits.parse().ok()
}

/// The answer cut at its numbered headings: what comes before the first,
/// and each numbered part, the heading line left out.
fn split_by_number(answer: &str) -> (String, Vec<(usize, String)>) {
    let mut before = Vec::new();
    let mut parts: Vec<(usize, Vec<&str>)> = Vec::new();
    for line in answer.lines() {
        match heading_number(line) {
            Some(number) => parts.push((number, Vec::new())),
            None => match parts.last_mut() {
                Some((_, lines)) => lines.push(line),
                None => before.push(line),
            },
        }
    }
    let parts = parts
        .into_iter()
        .map(|(number, lines)| (number, lines.join("\n").trim().to_string()))
        .collect();
    (before.join("\n").trim().to_string(), parts)
}

fn from_person(text: &str, at: Option<String>) -> ReviewAnswerMessage {
    ReviewAnswerMessage {
        from_agent: false,
        text: text.to_string(),
        html: None,
        at,
    }
}

fn from_agent(text: &str, at: Option<String>) -> ReviewAnswerMessage {
    ReviewAnswerMessage {
        from_agent: true,
        text: text.to_string(),
        html: Some(render_markdown_html(text)),
        at,
    }
}

/// Whether an agent with this status may still answer a prompt: one the
/// transcript has (`seen`) only while it works.
fn may_still_answer(status: AgentStatus, seen: bool) -> bool {
    match status {
        AgentStatus::Busy | AgentStatus::Running | AgentStatus::Unknown => true,
        AgentStatus::Idle => !seen,
        AgentStatus::NoAgent | AgentStatus::Stopped => false,
    }
}

/// The review's answers, from its comments, the messages sent and its
/// agent's transcript.
fn answers_from(
    review: &Review,
    agent_id: Uuid,
    comments: &[ReviewComment],
    messages: &[ReviewMessage],
    transcript: &[Message],
    status: AgentStatus,
) -> ReviewAnswers {
    let turns = turns_of(transcript);
    let review_prompt = format!("This is Review {} of the branch", review.number);
    let submitted = turns
        .iter()
        .position(|turn| turn.prompt.trim_start().starts_with(&review_prompt));
    let mut used: Vec<bool> = turns.iter().map(|_| false).collect();
    if let Some(index) = submitted {
        used[index] = true;
    }
    // Each message's turn: the first unused one after the review's
    // prompt with the same text
    let message_turns: Vec<Option<usize>> = messages
        .iter()
        .map(|message| {
            let prompt = normalized(&message.prompt);
            let start = submitted.map_or(0, |index| index + 1);
            let found = (start..turns.len())
                .find(|&index| !used[index] && normalized(&turns[index].prompt) == prompt);
            if let Some(index) = found {
                used[index] = true;
            }
            found
        })
        .collect();

    let first_answer = submitted.map(|index| &turns[index]);
    let (before, parts) = first_answer
        .map(|turn| split_by_number(&turn.answer_text()))
        .unwrap_or_default();
    let first_answer_at = first_answer.and_then(|turn| turn.answer_at.clone());
    let first_waiting = first_answer.is_none_or(|turn| turn.answer_text().is_empty());

    let answered_comments = comments
        .iter()
        .enumerate()
        .map(|(index, comment)| {
            let number = index + 1;
            let mut thread = Vec::new();
            if let Some((_, text)) = parts.iter().find(|(part, _)| *part == number)
                && !text.is_empty()
            {
                thread.push(from_agent(text, first_answer_at.clone()));
            }
            let mut waiting = first_waiting;
            let mut seen = first_answer.is_some();
            for (message, turn) in messages.iter().zip(&message_turns) {
                if message.comment_id != Some(comment.id) {
                    continue;
                }
                thread.push(from_person(
                    &message.body,
                    Some(message.inserted_at.to_rfc3339()),
                ));
                let answer = turn.map(|index| &turns[index]);
                let text = answer.map(Turn::answer_text).unwrap_or_default();
                if !text.is_empty() {
                    thread.push(from_agent(
                        &text,
                        answer.and_then(|turn| turn.answer_at.clone()),
                    ));
                }
                waiting = text.is_empty();
                seen = answer.is_some();
            }
            ReviewCommentAnswers {
                comment_id: comment.id,
                messages: thread,
                answering: waiting && may_still_answer(status, seen),
            }
        })
        .collect();

    // Each entry with when it was, to put them in order, and, for the
    // person's, whether the transcript has it
    let mut general: Vec<(DateTime<Utc>, ReviewAnswerMessage, bool)> = Vec::new();
    let lone_answer = if parts.is_empty() {
        first_answer.map(Turn::answer_text).unwrap_or_default()
    } else {
        before
    };
    if !lone_answer.is_empty() {
        let at = first_answer_at.clone();
        general.push((time_of(at.as_deref()), from_agent(&lone_answer, at), true));
    }
    let push_turn = |general: &mut Vec<_>,
                     person: ReviewAnswerMessage,
                     at: DateTime<Utc>,
                     answer: Option<&Turn>| {
        general.push((at, person, answer.is_some()));
        let text = answer.map(Turn::answer_text).unwrap_or_default();
        if !text.is_empty() {
            let answer_at = answer.and_then(|turn| turn.answer_at.clone());
            let when = answer_at
                .as_deref()
                .map_or(at, |answer_at| time_of(Some(answer_at)));
            general.push((when, from_agent(&text, answer_at), true));
        }
    };
    for (message, turn) in messages.iter().zip(&message_turns) {
        if message.comment_id.is_some() {
            continue;
        }
        let answer = turn.map(|index| &turns[index]);
        let at = answer
            .and_then(|turn| turn.at.as_deref())
            .map_or(message.inserted_at, |at| time_of(Some(at)));
        let person = from_person(&message.body, Some(at.to_rfc3339()));
        push_turn(&mut general, person, at, answer);
    }
    let after_review = submitted.map_or(0, |index| index + 1);
    for (index, turn) in turns.iter().enumerate().skip(after_review) {
        if used[index] {
            continue;
        }
        let person = from_person(&turn.prompt, turn.at.clone());
        push_turn(
            &mut general,
            person,
            time_of(turn.at.as_deref()),
            Some(turn),
        );
    }
    general.sort_by_key(|(at, _, _)| *at);
    // The whole review waits while the last word is the person's
    let general_answering = general
        .last()
        .is_some_and(|(_, last, seen)| !last.from_agent && may_still_answer(status, *seen));

    ReviewAnswers {
        review_id: review.id,
        agent_id,
        comments: answered_comments,
        general: general.into_iter().map(|(_, message, _)| message).collect(),
        general_answering,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: MessageRole, text: &str, at: &str) -> Message {
        Message {
            id: Uuid::now_v7().to_string(),
            role,
            timestamp: Some(at.to_string()),
            note: None,
            parts: vec![MessagePart::Text {
                html: render_markdown_html(text),
                markdown: text.to_string(),
            }],
        }
    }

    fn review() -> Review {
        let now = Utc::now();
        Review {
            id: Uuid::now_v7(),
            project_id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            number: 2,
            note: String::new(),
            plan: None,
            agent_id: Some(Uuid::now_v7()),
            submitted_at: Some(now),
            inserted_at: now,
            updated_at: now,
            version: 2,
            deleted_at: None,
        }
    }

    fn comment(review: &Review, line: i32) -> ReviewComment {
        let now = Utc::now();
        ReviewComment {
            id: Uuid::now_v7(),
            review_id: review.id,
            project_id: review.project_id,
            user_id: review.user_id,
            path: "src/prompts.rs".to_string(),
            line,
            end_line: line,
            line_text: String::new(),
            commit_sha: "a367a9e".to_string(),
            body: format!("About line {line}?"),
            resolved_at: None,
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    fn sent(review: &Review, comment_id: Option<Uuid>, body: &str, prompt: &str) -> ReviewMessage {
        let now = Utc::now();
        ReviewMessage {
            id: Uuid::now_v7(),
            review_id: review.id,
            comment_id,
            user_id: review.user_id,
            body: body.to_string(),
            prompt: prompt.to_string(),
            inserted_at: now,
            updated_at: now,
            version: 1,
            deleted_at: None,
        }
    }

    fn texts(messages: &[ReviewAnswerMessage]) -> Vec<(bool, &str)> {
        messages
            .iter()
            .map(|message| (message.from_agent, message.text.as_str()))
            .collect()
    }

    #[test]
    fn reviews_answers_heading_numbers() {
        assert_eq!(heading_number("## 1"), Some(1));
        assert_eq!(heading_number("### 12. On the trim"), Some(12));
        assert_eq!(heading_number("# 3)"), Some(3));
        assert_eq!(heading_number("## Summary"), None);
        assert_eq!(heading_number("#### 1"), None);
        assert_eq!(heading_number("## 1st"), None);
        assert_eq!(heading_number("1. a list item"), None);
    }

    #[test]
    fn reviews_answers_split_the_first_answer_by_number_and_find_each_reply() {
        let review = review();
        let first = comment(&review, 1);
        let second = comment(&review, 2);
        let reply = sent(
            &review,
            Some(second.id),
            "And for tabs?",
            "On 2 (src/prompts.rs:2): And for tabs?",
        );
        let general = sent(&review, None, "Thanks", "Thanks");
        let transcript = [
            message(
                MessageRole::User,
                "This is Review 2 of the branch `x`…",
                "2026-12-22T10:00:00Z",
            ),
            message(
                MessageRole::Assistant,
                "Two notes.\n\n## 1\nIt's fine.\n\n## 2. Trim\nIt drops `\\r`.",
                "2026-12-22T10:01:00Z",
            ),
            message(
                MessageRole::User,
                "On 2 (src/prompts.rs:2):\n And for tabs?",
                "2026-12-22T10:02:00Z",
            ),
            message(MessageRole::Assistant, "Tabs stay.", "2026-12-22T10:03:00Z"),
            message(MessageRole::User, "Run the tests", "2026-12-22T10:04:00Z"),
            message(MessageRole::Assistant, "They pass.", "2026-12-22T10:05:00Z"),
            message(MessageRole::User, "Thanks", "2026-12-22T10:06:00Z"),
        ];

        let answers = answers_from(
            &review,
            Uuid::now_v7(),
            &[first.clone(), second.clone()],
            &[reply, general],
            &transcript,
            AgentStatus::Busy,
        );

        assert_eq!(
            texts(&answers.comments[0].messages),
            vec![(true, "It's fine.")]
        );
        assert!(!answers.comments[0].answering);
        assert_eq!(
            texts(&answers.comments[1].messages),
            vec![
                (true, "It drops `\\r`."),
                (false, "And for tabs?"),
                (true, "Tabs stay.")
            ]
        );
        assert!(!answers.comments[1].answering);
        let general_texts = texts(&answers.general);
        assert_eq!(general_texts[0], (true, "Two notes."));
        assert!(general_texts.contains(&(false, "Run the tests")));
        assert!(general_texts.contains(&(true, "They pass.")));
        assert!(general_texts.contains(&(false, "Thanks")));
        assert!(
            answers.general_answering,
            "Thanks has no answer yet, and the agent works"
        );
        assert!(
            answers.comments[1].messages[2]
                .html
                .as_deref()
                .is_some_and(|html| html.contains("Tabs stay."))
        );
    }

    #[test]
    fn reviews_answers_wait_for_the_first_answer_and_keep_an_unnumbered_one_whole() {
        let review = review();
        let comments = [comment(&review, 1)];
        let waiting = answers_from(
            &review,
            Uuid::now_v7(),
            &comments,
            &[],
            &[],
            AgentStatus::Idle,
        );
        assert!(
            waiting.comments[0].answering,
            "the prompt isn't in the transcript yet"
        );
        let stopped = answers_from(
            &review,
            Uuid::now_v7(),
            &comments,
            &[],
            &[],
            AgentStatus::Stopped,
        );
        assert!(!stopped.comments[0].answering);

        let transcript = [
            message(
                MessageRole::User,
                "This is Review 2 of the branch `x`…",
                "2026-12-22T10:00:00Z",
            ),
            message(
                MessageRole::Assistant,
                "All of it looks fine.",
                "2026-12-22T10:01:00Z",
            ),
        ];
        let unnumbered = answers_from(
            &review,
            Uuid::now_v7(),
            &comments,
            &[],
            &transcript,
            AgentStatus::Idle,
        );
        assert!(unnumbered.comments[0].messages.is_empty());
        assert!(!unnumbered.comments[0].answering);
        assert_eq!(
            texts(&unnumbered.general),
            vec![(true, "All of it looks fine.")]
        );
    }
}
