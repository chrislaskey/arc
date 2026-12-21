//! Reads the status Claude Code keeps for each running session in
//! `~/.claude/sessions/<pid>.json`. Brought over from Code Reviewer's
//! `services/agents/claude_code.rs`.
//!
//! The files are undocumented and may change between Claude Code
//! versions, so every field but `pid` is optional and an unreadable file
//! is none. A file of an exited process can linger, so callers find the
//! process first.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    pid: u32,
    session_id: Option<String>,
    status: Option<String>,
    status_updated_at: Option<u64>,
}

/// A running Claude Code, as its status file says.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ClaudeCodeSession {
    pub pid: u32,
    /// Its current session id: the one Arc started it with, until a
    /// `/clear` starts another.
    pub session_id: Option<String>,
    /// As Claude Code reports it. Seen: `busy`, `idle` and `shell`.
    pub status: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub status_updated_at: Option<u64>,
}

/// Where Claude Code keeps its files: `~/.claude`.
pub fn claude_directory() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".claude"))
}

/// Where Claude Code keeps its status files, in its directory.
pub fn sessions_directory(claude_directory: &Path) -> PathBuf {
    claude_directory.join("sessions")
}

/// Where Claude Code keeps its transcripts, a folder per project, in
/// its directory.
pub fn projects_directory(claude_directory: &Path) -> PathBuf {
    claude_directory.join("projects")
}

/// The status file of the Claude Code process `pid`, if there is one it
/// can read.
pub async fn read_session(directory: &Path, pid: u32) -> Option<ClaudeCodeSession> {
    let contents = tokio::fs::read(directory.join(format!("{pid}.json")))
        .await
        .ok()?;
    let file: SessionFile = serde_json::from_slice(&contents).ok()?;
    (file.pid == pid).then_some(ClaudeCodeSession {
        pid: file.pid,
        session_id: file.session_id,
        status: file.status,
        status_updated_at: file.status_updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn claude_code_read_session() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(
            folder.path().join("39100.json"),
            r#"{"pid":39100,"sessionId":"f76f","cwd":"/code","status":"busy",
                "tmux":"my.session:@33.%60","statusUpdatedAt":1792782978463,"unknown":1}"#,
        )
        .expect("written");
        std::fs::write(folder.path().join("5.json"), "not json").expect("written");

        let session = read_session(folder.path(), 39100).await.expect("read");
        assert_eq!(session.session_id.as_deref(), Some("f76f"));
        assert_eq!(session.status.as_deref(), Some("busy"));
        assert_eq!(session.status_updated_at, Some(1792782978463));
        assert_eq!(read_session(folder.path(), 5).await, None);
        assert_eq!(read_session(folder.path(), 6).await, None);
    }
}
