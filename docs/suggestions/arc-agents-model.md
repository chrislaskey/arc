# Showing an agent's current model

These are the places Arc could read the model from, checked on 2026-12-21. The recommended ones were built the same day: `read_model` in `claude_code_transcript.rs` and `codex_transcript.rs` fills `Transcript::model`, shown as a badge in the agent's status bar. The Codex one is still unchecked against a real rollout.

## Claude Code

1. **The transcript, `message.model` on each assistant line.** Arc already reads it to size the context window (`claude_code_transcript.rs`, `claude_context_window`). It is the model that wrote the last reply, like `claude-opus-5-5`. Subagent lines (`isSidechain`) carry their own model and are skipped. It costs nothing new. Its gap: after `/model`, it shows the old model until the next reply.
2. **The `/model` command in the transcript.** The transcript keeps the command (`<command-name>/model</command-name>`) and its output, like ``Set model to `Opus 5.5` and saved as your default…``. Arc already folds these into notes. Taking the newest of (1) and (2) closes the gap in (1). The output is a display name and its wording may change between versions.
3. **The status file, `~/.claude/sessions/<pid>.json`.** Arc reads it for busy/idle. Today it has no model field (seen: `status`, `sessionId`, `version`, `name`, `cwd`…). It could gain one in a later version; the reader already treats every field as optional.
4. **The status line's input.** Claude Code passes the status line command JSON with `model.id` and `model.display_name`, live, `/model` included. Arc would start the agent with `--settings` naming a status line script that writes the JSON to a file per agent. It replaces the person's own status line in that terminal, unless the script runs theirs too.
5. **A `SessionStart` hook.** Its input includes the model, but only at start, so it misses `/model`.
6. **What Arc starts it with.** If New picks the model and passes `--model`, Arc knows it from the start without reading anything. It goes stale after `/model`, so it pairs with (1) and (2).

Recommended: (1) plus (2), shown as a badge in the status bar, like `opus-5-5`. Add (6) only if New should offer a choice of model.

## Codex

Codex wasn't installed here, so none of this was checked against a real rollout.

1. **The rollout's `turn_context` lines.** Codex writes one per turn, with the turn's `model` (like `gpt-5-codex`) and its reasoning `effort`. Arc's reader skips them today (`codex_transcript.rs`). Reading the last one gives the current model, `/model` included from the next turn on.
2. **The rollout's `session_meta` line.** It names the model provider, not the model.
3. **`~/.codex/config.toml`'s `model`.** The default for new sessions only, not what a running one uses.
4. **What Arc starts it with (`codex --model …`)**, as for Claude Code.
5. **Codex's app server.** Code Reviewer talked to it. It can report a thread's settings, but it is a larger piece than one badge needs.

Recommended: (1), checked against a real rollout first.

## Both

The transcript readers would add `model: Option<String>` to `Transcript` (`core/src/services/agents/messages.rs`), beside `context_usage`. Then the status bar shows it next to the context percentage. Reasoning effort could come the same way: Codex's `effort`, and Claude Code's from its `/effort` command output.
