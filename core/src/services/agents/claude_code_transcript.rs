//! Reads a Claude Code session's messages from the transcript Claude Code
//! writes to `~/.claude/projects/<directory>/<session id>.jsonl`, one
//! JSON object per line. From Code Reviewer's
//! `services/agents/claude_code_chat.rs`.
//!
//! The transcript is undocumented and may change between Claude Code
//! versions, so lines that don't parse, and kinds of lines or content the
//! page doesn't show, are skipped. The user's and the assistant's messages
//! are kept, with each tool call paired with its result, and so are the
//! lines Claude Code writes as the user's, as notes saying what they are.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::data::app_agents::AgentProgram;
use crate::services::agents::markdown_html::render_markdown_html;
use crate::services::agents::messages::{
    ContextUsage, MAX_TOOL_SUMMARY_CHARS, Message, MessageNote, MessageNoteKind, MessagePart,
    MessageRole, ToolResult, Transcript, TranscriptError, content_text, find_in_subdirectories,
    shorten, strip_tags, summarize_messages, tag_contents, text_part, tool_summary, tool_text,
    validate_session_id,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TranscriptLine {
    #[serde(rename = "type")]
    kind: String,
    uuid: Option<String>,
    timestamp: Option<String>,
    message: Option<TranscriptMessage>,
    /// A subagent's message.
    #[serde(default)]
    is_sidechain: bool,
    /// Context Claude Code adds, not typed by the user.
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_compact_summary: bool,
    /// Who wrote a user line: `human` when the user typed it.
    origin: Option<TranscriptOrigin>,
}

#[derive(Deserialize)]
struct TranscriptOrigin {
    kind: String,
}

#[derive(Deserialize)]
struct TranscriptMessage {
    id: Option<String>,
    content: Value,
    model: Option<String>,
    usage: Option<TranscriptUsage>,
}

/// The tokens of one API response.
#[derive(Deserialize)]
struct TranscriptUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

const ONE_MILLION_TOKENS: u64 = 1_000_000;
const TWO_HUNDRED_THOUSAND_TOKENS: u64 = 200_000;
/// Model families with a 1M token window. Every other Claude model has 200K.
const ONE_MILLION_TOKEN_MODELS: [&str; 9] = [
    "claude-fable-",
    "claude-mythos-",
    "claude-opus-5",
    "claude-sonnet-5",
    "claude-haiku-5",
    "claude-opus-4-6",
    "claude-opus-4-7",
    "claude-opus-4-8",
    "claude-sonnet-4-6",
];

/// The messages of the Claude Code session `session_id`, from its
/// transcript in a folder of `projects_directory`, `~/.claude/projects`.
/// Reads the whole transcript, so call it from a blocking task.
pub fn read_transcript(
    projects_directory: &Path,
    session_id: &str,
) -> Result<Transcript, TranscriptError> {
    validate_session_id(session_id)?;
    let path = find_in_subdirectories(
        projects_directory,
        Path::new(&format!("{session_id}.jsonl")),
    )
    .ok_or_else(|| TranscriptError::NotFound(session_id.to_string()))?;
    let contents = std::fs::read_to_string(&path).map_err(|error| TranscriptError::Unreadable {
        path: path.display().to_string(),
        error: error.to_string(),
    })?;
    let messages = parse_transcript(&contents);
    Ok(Transcript {
        agent: AgentProgram::Claude,
        path: path.display().to_string(),
        has_tool_results: true,
        summary: summarize_messages(&messages),
        messages,
        context_usage: read_context_usage(&contents),
        model: read_model(&contents),
    })
}

/// How much of a transcript's end `read_last_message` reads.
const LAST_MESSAGE_TAIL_BYTES: u64 = 256 * 1024;

/// The first line of the latest prompt or answer of the Claude Code
/// session `session_id`, shortened, read from the transcript's end
/// alone. `None` when there is none or it can't be read. Reads the disk,
/// so call it from a blocking task.
pub fn read_last_message(projects_directory: &Path, session_id: &str) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    validate_session_id(session_id).ok()?;
    let path = find_in_subdirectories(
        projects_directory,
        Path::new(&format!("{session_id}.jsonl")),
    )?;
    let mut file = std::fs::File::open(path).ok()?;
    let start = file
        .metadata()
        .ok()?
        .len()
        .saturating_sub(LAST_MESSAGE_TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let tail = String::from_utf8_lossy(&bytes);
    // A read from the middle starts inside a line.
    let tail = if start > 0 {
        tail.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        &tail
    };
    parse_transcript(tail)
        .iter()
        .rev()
        .filter(|message| message.role != MessageRole::Note)
        .find_map(|message| {
            message.parts.iter().find_map(|part| match part {
                MessagePart::Text { markdown, .. } => markdown
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .map(|line| shorten(line, MAX_TOOL_SUMMARY_CHARS)),
                _ => None,
            })
        })
}

/// The context window use the latest main assistant message reports: its
/// input, cache read and cache creation tokens.
fn read_context_usage(contents: &str) -> Option<ContextUsage> {
    contents.lines().rev().find_map(|line| {
        let line = serde_json::from_str::<TranscriptLine>(line).ok()?;
        if line.kind != "assistant" || line.is_sidechain {
            return None;
        }
        let message = line.message?;
        let usage = message.usage?;
        let used_tokens =
            usage.input_tokens + usage.cache_creation_input_tokens + usage.cache_read_input_tokens;
        let window_tokens = message.model.as_deref().and_then(claude_context_window);
        Some(ContextUsage::new(used_tokens, window_tokens))
    })
}

/// How Claude Code's `/model` says which model it switched to, or kept.
const MODEL_COMMAND_OUTPUTS: [&str; 2] = ["Set model to ", "Kept model as "];

/// The model of the latest main assistant message, or the one a later
/// `/model` switched to, whichever is newer. Claude Code writes
/// `<synthetic>` as the model of messages it makes itself, like an API
/// error, so those are skipped.
fn read_model(contents: &str) -> Option<String> {
    contents.lines().rev().find_map(|line| {
        let line = serde_json::from_str::<TranscriptLine>(line).ok()?;
        if line.is_sidechain {
            return None;
        }
        let message = line.message?;
        match line.kind.as_str() {
            "assistant" => message.model.filter(|model| !model.starts_with('<')),
            "user" => model_command_output_model(message.content.as_str()?),
            _ => None,
        }
    })
}

/// The model named in the output of `/model`, like
/// ``<local-command-stdout>Set model to `Opus 5.5` and saved as your
/// default…</local-command-stdout>``. Older versions bold the name with
/// terminal codes instead of backticks.
fn model_command_output_model(content: &str) -> Option<String> {
    let output = strip_terminal_styles(&tag_contents(content, "local-command-stdout")?);
    let rest = MODEL_COMMAND_OUTPUTS
        .iter()
        .find_map(|prefix| output.strip_prefix(prefix))?;
    let name = rest.split(" and ").next()?.trim().trim_matches('`').trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The context window of a Claude model id, like `claude-opus-5-5`, also
/// with a provider prefix like `us.anthropic.`.
fn claude_context_window(model: &str) -> Option<u64> {
    let model = &model[model.find("claude-")?..];
    if ONE_MILLION_TOKEN_MODELS
        .iter()
        .any(|family| model.starts_with(family))
    {
        Some(ONE_MILLION_TOKENS)
    } else {
        Some(TWO_HUNDRED_THOUSAND_TOKENS)
    }
}

fn parse_transcript(contents: &str) -> Vec<Message> {
    let mut messages: Vec<Message> = Vec::new();
    // Where each tool call is: its message's and its part's index.
    let mut tool_uses: HashMap<String, (usize, usize)> = HashMap::new();

    for line in contents.lines() {
        // The last line can be half written.
        let Ok(line) = serde_json::from_str::<TranscriptLine>(line) else {
            continue;
        };
        if line.is_sidechain {
            continue;
        }
        let role = match line.kind.as_str() {
            "user" => MessageRole::User,
            "assistant" if !line.is_meta => MessageRole::Assistant,
            _ => continue,
        };
        let Some(message) = &line.message else {
            continue;
        };
        if role == MessageRole::User {
            let text = content_text(&message.content);
            if let Some(kind) = note_kind(&line, &text) {
                let id = line
                    .uuid
                    .clone()
                    .unwrap_or_else(|| format!("line-{}", messages.len()));
                messages.extend(note_message(id, line.timestamp.clone(), kind, &text));
                continue;
            }
        }

        let mut parts = Vec::new();
        for part in read_parts(&message.content) {
            match part {
                MessagePart::ToolResult {
                    tool_use_id,
                    result,
                } => {
                    let tool_use = tool_use_id
                        .as_ref()
                        .and_then(|id| tool_uses.get(id))
                        .and_then(|&(message, part)| {
                            messages.get_mut(message)?.parts.get_mut(part)
                        });
                    match tool_use {
                        Some(MessagePart::ToolUse { result: slot, .. }) => *slot = Some(result),
                        _ => parts.push(MessagePart::ToolResult {
                            tool_use_id,
                            result,
                        }),
                    }
                }
                part => parts.push(part),
            }
        }
        if parts.is_empty() {
            continue;
        }

        // An assistant message is written one content block per line.
        let continues_last = role == MessageRole::Assistant
            && message.id.is_some()
            && messages
                .last()
                .is_some_and(|last| last.role == role && Some(&last.id) == message.id.as_ref());
        if !continues_last {
            let id = match role {
                MessageRole::Assistant => message.id.clone().or(line.uuid),
                _ => line.uuid,
            };
            messages.push(Message {
                id: id.unwrap_or_else(|| format!("line-{}", messages.len())),
                role,
                timestamp: line.timestamp,
                note: None,
                parts: Vec::new(),
            });
        }
        let message_index = messages.len() - 1;
        let Some(last) = messages.last_mut() else {
            continue;
        };
        for part in parts {
            if let MessagePart::ToolUse { id, .. } = &part {
                tool_uses.insert(id.clone(), (message_index, last.parts.len()));
            }
            last.parts.push(part);
        }
    }
    make_ids_unique(&mut messages);
    messages
}

/// Suffixes repeated ids with `-2`, `-3`, and so on. A note Claude Code
/// writes between two lines of one assistant message, like an image's size
/// after a `Read`, splits it into two messages with the message's id.
fn make_ids_unique(messages: &mut [Message]) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for message in messages {
        let count = counts.entry(message.id.clone()).or_default();
        *count += 1;
        if *count > 1 {
            message.id = format!("{}-{count}", message.id);
        }
    }
}

/// Whether a user line is a note Claude Code wrote, and which kind. `None`
/// for a prompt the user typed and for tool results. Lines from older
/// versions, written without `origin`, are told apart by how they start.
fn note_kind(line: &TranscriptLine, text: &str) -> Option<MessageNoteKind> {
    if line.is_compact_summary {
        return Some(MessageNoteKind::CompactSummary);
    }
    if line.is_meta {
        return Some(MessageNoteKind::Context);
    }
    match line.origin.as_ref().map(|origin| origin.kind.as_str()) {
        Some("human") => return None,
        Some("task-notification") => return Some(MessageNoteKind::TaskNotification),
        Some(_) => return Some(MessageNoteKind::Other),
        None => {}
    }
    let text = text.trim_start();
    if text.is_empty() {
        return None;
    }
    let kind = if text.starts_with("<command-name>") || text.starts_with('/') {
        MessageNoteKind::Command
    } else if text.starts_with("<local-command-") {
        MessageNoteKind::CommandOutput
    } else if text.starts_with("<task-notification>") {
        MessageNoteKind::TaskNotification
    } else if text.starts_with("[Request interrupted") {
        MessageNoteKind::Interrupted
    } else {
        MessageNoteKind::Other
    };
    Some(kind)
}

fn note_message(
    id: String,
    timestamp: Option<String>,
    kind: MessageNoteKind,
    text: &str,
) -> Option<Message> {
    let text = strip_terminal_styles(text.trim());
    if text.is_empty() {
        return None;
    }
    let part = match kind {
        MessageNoteKind::CompactSummary => MessagePart::Text {
            html: render_markdown_html(&text),
            markdown: text.clone(),
        },
        _ => MessagePart::PlainText {
            text: tool_text(text.clone()),
        },
    };
    Some(Message {
        id,
        role: MessageRole::Note,
        timestamp,
        note: Some(MessageNote {
            kind,
            summary: note_summary(kind, &text),
        }),
        parts: vec![part],
    })
}

/// One line saying what a note holds: a command with its arguments, a task's
/// outcome, or else its first line without tags.
fn note_summary(kind: MessageNoteKind, text: &str) -> String {
    let summary = match kind {
        MessageNoteKind::Command => tag_contents(text, "command-name").map(|name| {
            let arguments = tag_contents(text, "command-args").unwrap_or_default();
            format!("{name} {arguments}")
        }),
        MessageNoteKind::TaskNotification => {
            tag_contents(text, "summary").or_else(|| tag_contents(text, "status"))
        }
        _ => None,
    };
    let summary = summary.unwrap_or_else(|| strip_tags(text));
    let first_line = summary
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    shorten(first_line, MAX_TOOL_SUMMARY_CHARS)
}

/// Takes out terminal colour and style codes, like `\x1b[2m`, that command
/// output keeps.
fn strip_terminal_styles(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' && characters.peek() == Some(&'[') {
            characters.next();
            for code in characters.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            stripped.push(character);
        }
    }
    stripped
}

/// The parts of a message's `content`: a string, or a list of blocks.
fn read_parts(content: &Value) -> Vec<MessagePart> {
    match content {
        Value::String(text) => text_part(text).into_iter().collect(),
        Value::Array(blocks) => blocks.iter().filter_map(read_block).collect(),
        _ => Vec::new(),
    }
}

fn read_block(block: &Value) -> Option<MessagePart> {
    match block.get("type")?.as_str()? {
        "text" => text_part(block.get("text")?.as_str()?),
        "thinking" => {
            let text = block.get("thinking")?.as_str()?.trim();
            // Thinking is often written empty, with only its signature.
            (!text.is_empty()).then(|| MessagePart::Thinking {
                text: text.to_string(),
            })
        }
        "tool_use" => {
            let input = block.get("input").unwrap_or(&Value::Null);
            Some(MessagePart::ToolUse {
                id: block.get("id")?.as_str()?.to_string(),
                name: block.get("name")?.as_str()?.to_string(),
                summary: tool_summary(input),
                input: tool_text(serde_json::to_string_pretty(input).unwrap_or_default()),
                result: None,
            })
        }
        "tool_result" => Some(MessagePart::ToolResult {
            tool_use_id: block
                .get("tool_use_id")
                .and_then(Value::as_str)
                .map(str::to_string),
            result: ToolResult {
                output: tool_text(tool_result_text(block.get("content"))),
                is_error: block
                    .get("is_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
        }),
        _ => None,
    }
}

/// A result's content is a string, or a list of text and image blocks.
fn tool_result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .map(|block| match block.get("type").and_then(Value::as_str) {
                Some("text") => block
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                Some(other) => format!("[{other}]"),
                None => String::new(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::agents::messages::ToolCallCount;

    const TRANSCRIPT: &str = r#"{"type":"mode","mode":"normal","sessionId":"s1"}
{"type":"user","uuid":"u1","timestamp":"2026-11-04T19:50:08.854Z","isSidechain":false,"origin":{"kind":"human"},"message":{"role":"user","content":"Fix the **bug**"}}
{"type":"user","uuid":"u0","isMeta":true,"message":{"role":"user","content":"<system-reminder>context</system-reminder>"}}
{"type":"assistant","uuid":"a1","message":{"id":"msg_1","role":"assistant","content":[{"type":"thinking","thinking":"","signature":"x"}]}}
{"type":"assistant","uuid":"a2","message":{"id":"msg_1","role":"assistant","content":[{"type":"text","text":"Looking."}]}}
{"type":"assistant","uuid":"a3","message":{"id":"msg_1","role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"ls"}}]}}
{"type":"user","uuid":"u2","message":{"role":"user","content":[{"tool_use_id":"toolu_1","type":"tool_result","content":"Cargo.toml","is_error":false}]}}
{"type":"user","uuid":"u3","isSidechain":true,"message":{"role":"user","content":"a subagent's prompt"}}
{"type":"assistant","uuid":"a4","message":{"id":"msg_2","role":"assistant","content":[{"type":"text","text":"Done"#;

    #[test]
    fn claude_code_transcript_reads_the_users_and_the_assistants_messages() {
        let messages = parse_transcript(TRANSCRIPT);

        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].role, MessageRole::User);
        assert_eq!(messages[0].id, "u1");
        assert_eq!(
            messages[0].parts,
            vec![MessagePart::Text {
                html: render_markdown_html("Fix the **bug**"),
                markdown: "Fix the **bug**".to_string(),
            }]
        );
        assert_eq!(messages[1].role, MessageRole::Note);
        assert_eq!(messages[2].role, MessageRole::Assistant);
        assert_eq!(messages[2].id, "msg_1");
    }

    const NOTES: &str = r#"{"type":"user","uuid":"n1","isMeta":true,"message":{"role":"user","content":"<system-reminder>\nRead AGENTS.md\n</system-reminder>"}}
{"type":"user","uuid":"n2","isCompactSummary":true,"isVisibleInTranscriptOnly":true,"message":{"role":"user","content":"This session is being **continued**."}}
{"type":"user","uuid":"n3","message":{"role":"user","content":"<command-name>/model</command-name>\n<command-message>model</command-message>\n<command-args>opus</command-args>"}}
{"type":"user","uuid":"n4","message":{"role":"user","content":"<local-command-stdout>\u001b[2mCompacted\u001b[22m</local-command-stdout>"}}
{"type":"user","uuid":"n5","origin":{"kind":"task-notification"},"message":{"role":"user","content":"<task-notification>\n<status>completed</status>\n<summary>Background command finished</summary>\n</task-notification>"}}
{"type":"user","uuid":"n6","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}
{"type":"user","uuid":"n7","origin":{"kind":"human"},"promptSource":"typed","message":{"role":"user","content":"<pasted>a prompt</pasted>"}}"#;

    #[test]
    fn claude_code_transcript_keeps_the_lines_claude_code_writes_as_notes() {
        let messages = parse_transcript(NOTES);

        let notes: Vec<_> = messages
            .iter()
            .filter_map(|message| message.note.as_ref())
            .map(|note| (note.kind, note.summary.as_str()))
            .collect();
        assert_eq!(
            notes,
            vec![
                (MessageNoteKind::Context, "Read AGENTS.md"),
                (
                    MessageNoteKind::CompactSummary,
                    "This session is being **continued**."
                ),
                (MessageNoteKind::Command, "/model opus"),
                (MessageNoteKind::CommandOutput, "Compacted"),
                (
                    MessageNoteKind::TaskNotification,
                    "Background command finished"
                ),
                (
                    MessageNoteKind::Interrupted,
                    "[Request interrupted by user]"
                ),
            ]
        );
        assert_eq!(messages[6].role, MessageRole::User);
        assert!(messages[6].is_prompt());
        assert_eq!(summarize_messages(&messages).prompts, 1);
        assert_eq!(summarize_messages(&messages).notes, 6);
    }

    const SPLIT_BY_A_NOTE: &str = r#"{"type":"assistant","uuid":"a1","message":{"id":"msg_1","role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"a.png"}}]}}
{"type":"user","uuid":"u1","message":{"role":"user","content":[{"tool_use_id":"toolu_1","type":"tool_result","content":"image"}]}}
{"type":"user","uuid":"n1","isMeta":true,"message":{"role":"user","content":"[Image: original 1170x2532]"}}
{"type":"assistant","uuid":"a2","message":{"id":"msg_1","role":"assistant","content":[{"type":"tool_use","id":"toolu_2","name":"Read","input":{"file_path":"b.png"}}]}}
{"type":"assistant","uuid":"a3","message":{"id":"msg_1","role":"assistant","content":[{"type":"text","text":"Both look right."}]}}"#;

    #[test]
    fn claude_code_transcript_gives_a_split_message_unique_ids() {
        let messages = parse_transcript(SPLIT_BY_A_NOTE);

        let ids: Vec<_> = messages.iter().map(|message| message.id.as_str()).collect();
        assert_eq!(ids, vec!["msg_1", "n1", "msg_1-2"]);
        assert_eq!(messages[2].parts.len(), 2);
    }

    #[test]
    fn claude_code_transcript_pairs_tool_calls_with_their_results() {
        let messages = parse_transcript(TRANSCRIPT);

        let [
            MessagePart::Text { .. },
            MessagePart::ToolUse {
                name,
                summary,
                input,
                result,
                ..
            },
        ] = messages[2].parts.as_slice()
        else {
            panic!(
                "expected a text and a tool call, got {:?}",
                messages[2].parts
            );
        };
        assert_eq!(name, "Bash");
        assert_eq!(summary, "ls");
        assert!(input.text.contains("\"command\": \"ls\""));
        let result = result.as_ref().expect("the result is paired");
        assert_eq!(result.output.text, "Cargo.toml");
        assert!(!result.is_error);
    }

    #[test]
    fn claude_code_transcript_summarizes_the_messages() {
        let summary = summarize_messages(&parse_transcript(TRANSCRIPT));

        assert_eq!(summary.prompts, 1);
        assert_eq!(summary.assistant_messages, 1);
        assert_eq!(summary.tool_calls, 1);
        assert_eq!(summary.failed_tool_calls, 0);
        assert_eq!(summary.tool_calls_without_result, 0);
        assert_eq!(
            summary.tool_calls_by_name,
            vec![ToolCallCount {
                name: "Bash".into(),
                count: 1
            }]
        );
        assert_eq!(
            summary.started_at.as_deref(),
            Some("2026-11-04T19:50:08.854Z")
        );
    }

    #[test]
    fn claude_code_transcript_reads_the_latest_context_usage() {
        let transcript = r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-5-5","content":[],"usage":{"input_tokens":5,"cache_creation_input_tokens":10,"cache_read_input_tokens":1000}}}
{"type":"assistant","message":{"id":"m2","model":"claude-opus-5-5","content":[],"usage":{"input_tokens":2,"cache_creation_input_tokens":3000,"cache_read_input_tokens":77000}}}
{"type":"assistant","isSidechain":true,"message":{"id":"m3","model":"claude-haiku-4-5","content":[],"usage":{"input_tokens":9}}}
{"type":"user","message":{"content":"next"}}"#;

        let usage = read_context_usage(transcript).expect("the usage is read");

        assert_eq!(usage, ContextUsage::new(80_002, Some(1_000_000)));
        assert_eq!(usage.percent_used, Some(9));
        assert_eq!(read_context_usage(TRANSCRIPT), None);
    }

    #[test]
    fn claude_code_transcript_reads_the_model_of_the_latest_main_reply() {
        let transcript = r#"{"type":"assistant","message":{"id":"m1","model":"claude-sonnet-5-5","content":[]}}
{"type":"assistant","message":{"id":"m2","model":"claude-opus-5-5","content":[]}}
{"type":"assistant","isSidechain":true,"message":{"id":"m3","model":"claude-haiku-5-5","content":[]}}
{"type":"assistant","message":{"id":"m4","model":"<synthetic>","content":[]}}
{"type":"user","message":{"content":"next"}}"#;

        assert_eq!(read_model(transcript).as_deref(), Some("claude-opus-5-5"));
        assert_eq!(read_model(TRANSCRIPT), None);
    }

    #[test]
    fn claude_code_transcript_reads_the_model_a_later_model_command_switched_to() {
        let switched = r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-5-5","content":[]}}
{"type":"user","message":{"content":"<local-command-stdout>Set model to `Sonnet 5.5` and saved as your default for new sessions</local-command-stdout>"}}"#;
        let bolded = r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-5-5","content":[]}}
{"type":"user","message":{"content":"<local-command-stdout>Set model to \u001b[1mFable 5\u001b[22m and saved as your default for new sessions</local-command-stdout>"}}"#;
        let kept = r#"{"type":"user","message":{"content":"<local-command-stdout>Kept model as `Opus 5.5`</local-command-stdout>"}}"#;
        let answered_after = format!(
            "{switched}\n{}",
            r#"{"type":"assistant","message":{"id":"m2","model":"claude-sonnet-5-5","content":[]}}"#
        );

        assert_eq!(read_model(switched).as_deref(), Some("Sonnet 5.5"));
        assert_eq!(read_model(bolded).as_deref(), Some("Fable 5"));
        assert_eq!(read_model(kept).as_deref(), Some("Opus 5.5"));
        assert_eq!(
            read_model(&answered_after).as_deref(),
            Some("claude-sonnet-5-5")
        );
    }

    #[test]
    fn claude_code_transcript_knows_claude_context_windows() {
        assert_eq!(claude_context_window("claude-sonnet-5-5"), Some(1_000_000));
        assert_eq!(
            claude_context_window("us.anthropic.claude-opus-4-8"),
            Some(1_000_000)
        );
        assert_eq!(claude_context_window("claude-haiku-4-5"), Some(200_000));
        assert_eq!(claude_context_window("gpt-6.1-sol"), None);
    }

    #[test]
    fn claude_code_transcript_read_transcript_finds_it_in_a_project_folder() {
        let projects = tempfile::tempdir().expect("a folder");
        let folder = projects.path().join("-code-arc");
        std::fs::create_dir_all(&folder).expect("made");
        let session_id = "03d0ee05-e0c2-403a-8b99-c7ce5d5623b1";
        std::fs::write(folder.join(format!("{session_id}.jsonl")), TRANSCRIPT).expect("written");

        let transcript = read_transcript(projects.path(), session_id).expect("read");
        assert_eq!(transcript.messages.len(), 3);
        assert_eq!(
            read_last_message(projects.path(), session_id).as_deref(),
            Some("Looking."),
            "the last line, half written, is skipped"
        );
        assert_eq!(read_last_message(projects.path(), "missing"), None);
        assert_eq!(
            read_transcript(projects.path(), "../secrets"),
            Err(TranscriptError::SessionIdInvalid("../secrets".to_string()))
        );
        assert!(matches!(
            read_transcript(projects.path(), "missing"),
            Err(TranscriptError::NotFound(_))
        ));
    }
}
