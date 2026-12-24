//! What each coding agent keeps about itself on the server's machine:
//! its status and its transcript. Brought over from Code Reviewer's
//! `services/agents/`; Cursor's `agent` and Codex's local server are
//! left out.

pub mod claude_code;
pub mod claude_code_transcript;
pub mod codex;
pub mod codex_transcript;
pub mod container;
pub mod markdown_html;
pub mod messages;
