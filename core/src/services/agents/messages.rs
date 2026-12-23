//! An agent's messages, read from its transcript, as the agent's page
//! shows them, whichever agent wrote it: Claude Code
//! (`claude_code_transcript.rs`), and Codex later. Also the helpers the
//! readers share. From Code Reviewer's `services/agents/chat.rs`, its
//! "chat" called messages here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::data::app_agents::AgentProgram;
use crate::services::agents::markdown_html::render_markdown_html;

/// Longer tool inputs and results are cut to this many characters, so a
/// large file read doesn't fill the page.
pub(crate) const MAX_TOOL_TEXT_CHARS: usize = 20_000;
/// The input fields that best say what a tool call does, in order.
pub(crate) const TOOL_SUMMARY_FIELDS: [&str; 9] = [
    "description",
    "command",
    "file_path",
    "pattern",
    "glob_pattern",
    "path",
    "url",
    "query",
    "prompt",
];
pub(crate) const MAX_TOOL_SUMMARY_CHARS: usize = 160;

/// Why a transcript could not be read.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TranscriptError {
    #[error("{0} is not a session id")]
    SessionIdInvalid(String),
    #[error("no transcript for the session {0}")]
    NotFound(String),
    #[error("could not read {path}: {error}")]
    Unreadable { path: String, error: String },
}

/// An agent's messages, as read from its transcript.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Transcript {
    /// The agent that wrote the transcript.
    pub agent: AgentProgram,
    /// The transcript's file.
    pub path: String,
    /// Whether the transcript has tool results. Cursor's doesn't, so its
    /// tool calls have none and that doesn't mean they are still running.
    pub has_tool_results: bool,
    pub messages: Vec<Message>,
    pub summary: MessagesSummary,
    /// How full the agent's context window was after its latest reply, when
    /// the transcript says.
    pub context_usage: Option<ContextUsage>,
    /// The model the agent uses now, when the transcript says: an id like
    /// `claude-opus-5-5` or `gpt-5-codex`, or a name like `Opus 5.5` the
    /// agent's CLI printed when it was switched to.
    pub model: Option<String>,
}

/// The tokens in an agent's context window after its latest reply.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ContextUsage {
    pub used_tokens: u64,
    /// The window's size, when the model's is known.
    pub window_tokens: Option<u64>,
    /// `used_tokens` as a whole percentage of `window_tokens`.
    pub percent_used: Option<u64>,
}

impl ContextUsage {
    pub fn new(used_tokens: u64, window_tokens: Option<u64>) -> Self {
        let percent_used = window_tokens
            .filter(|window| *window > 0)
            .map(|window| (used_tokens * 100).div_ceil(window).min(100));
        Self {
            used_tokens,
            window_tokens,
            percent_used,
        }
    }
}

/// Counts over all the messages, whatever the page filters.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct MessagesSummary {
    /// The messages the user typed (see `Message::is_prompt`).
    pub prompts: usize,
    pub assistant_messages: usize,
    /// Lines the agent's CLI wrote, like context and command output.
    pub notes: usize,
    pub thinking_blocks: usize,
    pub tool_calls: usize,
    pub failed_tool_calls: usize,
    /// Tool calls whose result isn't written yet, like one still running.
    pub tool_calls_without_result: usize,
    /// Each tool's name with how many times it was called, most called first.
    pub tool_calls_by_name: Vec<ToolCallCount>,
    /// The first message's timestamp. Cursor stamps only the prompts.
    pub started_at: Option<String>,
    /// The last message's timestamp, of those that have one.
    pub last_message_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ToolCallCount {
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Message {
    /// The transcript line's `uuid`, or the API message id when an assistant
    /// message spans several lines.
    pub id: String,
    pub role: MessageRole,
    /// Like `2026-11-04T19:50:08.854Z`.
    pub timestamp: Option<String>,
    /// What a `Note` message is; `None` for the other roles.
    pub note: Option<MessageNote>,
    pub parts: Vec<MessagePart>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
    /// A line the agent's CLI wrote as the user's, not typed by the user.
    Note,
}

/// What a line the agent's CLI wrote is, with one line saying what it holds.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct MessageNote {
    pub kind: MessageNoteKind,
    /// Like the command run or the background task's outcome.
    pub summary: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageNoteKind {
    /// Context added for the agent, like system reminders and skills.
    Context,
    /// The summary that continues a conversation after it was compacted.
    CompactSummary,
    /// A slash command the user ran, like `/compact`.
    Command,
    /// What a slash command printed.
    CommandOutput,
    /// A background task finished.
    TaskNotification,
    /// The user stopped the agent.
    Interrupted,
    Other,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    /// Markdown, rendered as HTML with raw HTML left out.
    Text {
        html: String,
        /// The text as written, for saving it.
        #[serde(default)]
        markdown: String,
    },
    /// Text shown as written, as a note's is, since it is mostly tags.
    PlainText {
        text: ToolText,
    },
    Thinking {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        /// One line from the input saying what the call does, like the
        /// command it runs or the file it reads. Empty when none says.
        summary: String,
        /// The input as pretty-printed JSON.
        input: ToolText,
        result: Option<ToolResult>,
    },
    /// A result whose tool call isn't in the transcript.
    ToolResult {
        tool_use_id: Option<String>,
        result: ToolResult,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ToolResult {
    pub output: ToolText,
    pub is_error: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ToolText {
    pub text: String,
    /// Whether `text` was cut to `MAX_TOOL_TEXT_CHARS`.
    pub truncated: bool,
}

impl Message {
    /// A message the user typed, not tool results passed back or a note.
    pub fn is_prompt(&self) -> bool {
        self.role == MessageRole::User
            && self
                .parts
                .iter()
                .any(|part| matches!(part, MessagePart::Text { .. }))
    }
}

pub(crate) fn summarize_messages(messages: &[Message]) -> MessagesSummary {
    let mut summary = MessagesSummary {
        prompts: messages
            .iter()
            .filter(|message| message.is_prompt())
            .count(),
        assistant_messages: messages
            .iter()
            .filter(|message| message.role == MessageRole::Assistant)
            .count(),
        notes: messages
            .iter()
            .filter(|message| message.role == MessageRole::Note)
            .count(),
        started_at: messages
            .iter()
            .find_map(|message| message.timestamp.clone()),
        last_message_at: messages
            .iter()
            .rev()
            .find_map(|message| message.timestamp.clone()),
        ..MessagesSummary::default()
    };
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for part in messages.iter().flat_map(|message| &message.parts) {
        match part {
            MessagePart::Thinking { .. } => summary.thinking_blocks += 1,
            MessagePart::ToolUse { name, result, .. } => {
                summary.tool_calls += 1;
                *counts.entry(name).or_default() += 1;
                match result {
                    Some(result) if result.is_error => summary.failed_tool_calls += 1,
                    Some(_) => {}
                    None => summary.tool_calls_without_result += 1,
                }
            }
            _ => {}
        }
    }
    summary.tool_calls_by_name = counts
        .into_iter()
        .map(|(name, count)| ToolCallCount {
            name: name.to_string(),
            count,
        })
        .collect();
    summary
        .tool_calls_by_name
        .sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    summary
}

/// Session ids are UUIDs; anything else could reach outside the
/// directory.
pub(crate) fn validate_session_id(session_id: &str) -> Result<(), TranscriptError> {
    let is_valid = !session_id.is_empty()
        && session_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-');
    if is_valid {
        Ok(())
    } else {
        Err(TranscriptError::SessionIdInvalid(session_id.to_string()))
    }
}

/// The `file_name` in any directory of `directory`, looked for in each
/// rather than spelling out the directory's name, which the agents don't
/// document.
pub(crate) fn find_in_subdirectories(directory: &Path, file_name: &Path) -> Option<PathBuf> {
    std::fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(file_name))
        .find(|path| path.is_file())
}

/// What's between `<tag>` and `</tag>`, trimmed.
pub(crate) fn tag_contents(text: &str, tag: &str) -> Option<String> {
    let start = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let length = text[start..].find(&format!("</{tag}>"))?;
    Some(text[start..start + length].trim().to_string())
}

/// Takes out tags like `<command-name>` and `</user_query>`.
pub(crate) fn strip_tags(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        stripped.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let name_length = after.trim_start_matches('/').find(|character: char| {
            !(character.is_ascii_alphanumeric() || "-_".contains(character))
        });
        let slash = usize::from(after.starts_with('/'));
        match name_length {
            Some(length) if length > 0 && after[slash + length..].starts_with('>') => {
                rest = &after[slash + length + 1..];
            }
            _ => {
                stripped.push('<');
                rest = after;
            }
        }
    }
    stripped.push_str(rest);
    stripped
}

/// The text of a message's `content`: a string, or its text blocks.
pub(crate) fn content_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text")?.as_str())
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    }
}

pub(crate) fn tool_summary(input: &Value) -> String {
    let first_line = TOOL_SUMMARY_FIELDS
        .iter()
        .filter_map(|field| input.get(field)?.as_str())
        .find_map(|value| value.lines().map(str::trim).find(|line| !line.is_empty()))
        .unwrap_or_default();
    shorten(first_line, MAX_TOOL_SUMMARY_CHARS)
}

pub(crate) fn shorten(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

pub(crate) fn text_part(text: &str) -> Option<MessagePart> {
    let text = text.trim();
    (!text.is_empty()).then(|| MessagePart::Text {
        html: render_markdown_html_marking_pasted_content(text),
        markdown: text.to_string(),
    })
}

/// Renders the text as Markdown, with each block the agent's CLI wrapped in
/// `<pasted_content id="…">` rendered on its own inside a `message-pasted` div,
/// instead of the tags showing as text.
fn render_markdown_html_marking_pasted_content(text: &str) -> String {
    let mut html = String::new();
    let mut rest = text;
    while let Some((before, pasted, after)) = split_at_pasted_content(rest) {
        html.push_str(&render_markdown_html(before));
        html.push_str(PASTED_CONTENT_OPENING_HTML);
        html.push_str(&render_markdown_html(pasted));
        html.push_str("</div>");
        rest = after;
    }
    html.push_str(&render_markdown_html(rest));
    html
}

const PASTED_CONTENT_OPENING_HTML: &str = "<div class=\"message-pasted\">";

/// The text before the first pasted block, the block's contents and the text
/// after it. The closing tag repeats the id: `</pasted_content id="…">`.
fn split_at_pasted_content(text: &str) -> Option<(&str, &str, &str)> {
    let opening_start = text.find("<pasted_content")?;
    let contents_start = opening_start + text[opening_start..].find('>')? + 1;
    let contents_length = text[contents_start..].find("</pasted_content")?;
    let closing_start = contents_start + contents_length;
    let after_start = closing_start + text[closing_start..].find('>')? + 1;
    Some((
        &text[..opening_start],
        text[contents_start..closing_start].trim(),
        &text[after_start..],
    ))
}

pub(crate) fn tool_text(text: String) -> ToolText {
    match text.char_indices().nth(MAX_TOOL_TEXT_CHARS) {
        Some((cut, _)) => ToolText {
            text: text[..cut].to_string(),
            truncated: true,
        },
        None => ToolText {
            text,
            truncated: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_cut_long_tool_text() {
        let text = tool_text("é".repeat(MAX_TOOL_TEXT_CHARS + 5));
        assert!(text.truncated);
        assert_eq!(text.text.chars().count(), MAX_TOOL_TEXT_CHARS);
    }

    #[test]
    fn messages_refuse_session_ids_that_are_paths() {
        assert!(validate_session_id("03d0ee05-e0c2-403a-8b99-c7ce5d5623b1").is_ok());
        assert!(validate_session_id("../secrets").is_err());
        assert!(validate_session_id("").is_err());
    }

    #[test]
    fn messages_render_pasted_content_without_its_tags() {
        let text = "Before\n\n<pasted_content id=\"df8b\">\nPasted *text*\n</pasted_content id=\"df8b\">\nAfter";
        let Some(MessagePart::Text { html, .. }) = text_part(text) else {
            panic!("expected a text part");
        };
        assert!(!html.contains("pasted_content"));
        assert_eq!(
            html,
            "<p>Before</p>\n<div class=\"message-pasted\"><p>Pasted <em>text</em></p>\n</div><p>After</p>\n"
        );
    }

    #[test]
    fn messages_leave_an_unclosed_pasted_content_tag_as_text() {
        let Some(MessagePart::Text { html, .. }) = text_part("<pasted_content id=\"a\"> no end")
        else {
            panic!("expected a text part");
        };
        assert!(html.contains("&lt;pasted_content"));
    }

    #[test]
    fn messages_strip_tags_but_not_other_angle_brackets() {
        assert_eq!(strip_tags("<a-b>x</a_b> 1 < 2 <=> <"), "x 1 < 2 <=> <");
    }
}
