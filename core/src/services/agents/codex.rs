//! Where OpenAI's Codex CLI keeps an agent's rollout, and whether it is
//! busy or idle. Codex picks its own session id and names its rollout
//! after it: `sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl`.
//! A running Codex is found with the rollout its process has open, read
//! with `lsof`, and is busy when that rollout was written to in the last
//! few seconds, since Codex reports no status. From Code Reviewer's
//! `services/agents/codex.rs` and `recent_writes.rs`, without their cache
//! of open files and without Codex's local server.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::process::Command;

const ROLLOUT_PREFIX: &str = "rollout-";
const ROLLOUT_EXTENSION: &str = ".jsonl";
const SESSIONS_DIRECTORY: &str = "sessions";
/// A session id is a UUID, like `5973b6c0-94b8-487b-a530-2aeb6098ae0e`.
const SESSION_ID_LENGTH: usize = 36;
/// A bit more than the pages' refresh interval, so a refresh doesn't
/// fall between two writes.
const BUSY_WINDOW: Duration = Duration::from_secs(10);

/// A running Codex, as its rollout says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodexSession {
    /// Its session id, from its rollout's name.
    pub session_id: Option<String>,
    /// Whether it wrote to its rollout in the last few seconds.
    pub busy: bool,
    /// The last write, in milliseconds since the Unix epoch.
    pub updated_at: Option<u64>,
}

/// Where Codex keeps its rollouts: `$CODEX_HOME/sessions`, else
/// `~/.codex/sessions`.
pub fn sessions_directory() -> Option<PathBuf> {
    match std::env::var_os("CODEX_HOME") {
        Some(codex_home) => Some(PathBuf::from(codex_home).join(SESSIONS_DIRECTORY)),
        None => std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".codex").join(SESSIONS_DIRECTORY)),
    }
}

/// The Codex process `pid`, from the rollout it has open, if it has one.
pub async fn read_session(pid: u32) -> Option<CodexSession> {
    let open_files = list_open_files(pid).await?;
    let rollout = find_in_open_files(&open_files, is_rollout)?;
    Some(session_for_rollout(&rollout).await)
}

async fn session_for_rollout(rollout: &Path) -> CodexSession {
    let modified = tokio::fs::metadata(rollout)
        .await
        .ok()
        .and_then(|m| m.modified().ok());
    CodexSession {
        session_id: session_id_of(rollout),
        busy: modified.is_some_and(|time| is_recent(time, SystemTime::now())),
        updated_at: modified.and_then(milliseconds_since_epoch),
    }
}

/// Read only a date and filename under the configured mount. Docker's
/// process ID belongs to Linux and cannot be passed to the host's lsof.
pub(super) async fn mounted_session(sessions: Option<&Path>, relative: &str) -> CodexSession {
    let session = CodexSession {
        session_id: None,
        busy: false,
        updated_at: None,
    };
    let mut parts = relative.split('/');
    for length in [4, 2, 2] {
        if !parts
            .next()
            .is_some_and(|part| part.len() == length && part.bytes().all(|b| b.is_ascii_digit()))
        {
            return session;
        }
    }
    if !parts.next().is_some_and(is_rollout_name) {
        return session;
    };
    if parts.next().is_some() {
        return session;
    }
    if let Some(sessions) = sessions {
        return session_for_rollout(&sessions.join(relative)).await;
    }
    CodexSession {
        session_id: session_id_of(Path::new(relative)),
        ..session
    }
}

/// Whether `path` names a rollout, in a `sessions` directory wherever
/// Codex's home is.
fn is_rollout(path: &str) -> bool {
    let path = Path::new(path);
    let in_sessions = path
        .components()
        .any(|component| component.as_os_str() == SESSIONS_DIRECTORY);
    in_sessions
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_rollout_name)
}

/// Whether a file's name is a rollout's.
pub fn is_rollout_name(file_name: &str) -> bool {
    file_name.starts_with(ROLLOUT_PREFIX) && file_name.ends_with(ROLLOUT_EXTENSION)
}

/// The session's id, the end of the rollout's name:
/// `rollout-2026-11-14T09-30-12-<session id>.jsonl`.
fn session_id_of(rollout: &Path) -> Option<String> {
    let name = rollout
        .file_name()?
        .to_str()?
        .strip_suffix(ROLLOUT_EXTENSION)?;
    let start = name.len().checked_sub(SESSION_ID_LENGTH)?;
    let session_id = name.get(start..)?;
    let is_uuid = session_id
        .chars()
        .all(|character| character.is_ascii_hexdigit() || character == '-')
        && session_id.matches('-').count() == 4;
    is_uuid.then(|| session_id.to_string())
}

/// The output of `lsof -p <pid> -Fn`: one `n<path>` line per open file.
async fn list_open_files(pid: u32) -> Option<String> {
    let output = Command::new("lsof")
        .args(["-p", &pid.to_string(), "-Fn"])
        .output()
        .await
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn find_in_open_files(open_files: &str, is_wanted: impl Fn(&str) -> bool) -> Option<PathBuf> {
    open_files
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .find(|path| is_wanted(path))
        .map(PathBuf::from)
}

fn is_recent(last_write: SystemTime, now: SystemTime) -> bool {
    now.duration_since(last_write).unwrap_or_default() <= BUSY_WINDOW
}

fn milliseconds_since_epoch(time: SystemTime) -> Option<u64> {
    let duration = time.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(duration.as_millis()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLLOUT: &str = "/Users/me/.codex/sessions/2026/11/14/\
                           rollout-2026-11-14T09-30-12-5973b6c0-94b8-487b-a530-2aeb6098ae0e.jsonl";

    #[test]
    fn codex_recognizes_rollouts() {
        assert!(is_rollout(ROLLOUT));
        assert!(!is_rollout("/Users/me/.codex/log/codex-tui.log"));
        assert!(!is_rollout("/Users/me/code/rollout-plan.jsonl"));
    }

    #[test]
    fn codex_reads_the_session_id_from_the_rollouts_name() {
        assert_eq!(
            session_id_of(Path::new(ROLLOUT)).as_deref(),
            Some("5973b6c0-94b8-487b-a530-2aeb6098ae0e")
        );
        assert_eq!(session_id_of(Path::new("rollout-short.jsonl")), None);
    }

    #[test]
    fn codex_finds_the_rollout_among_open_files() {
        let open_files = format!("p55812\nn/Users/me/code\nn{ROLLOUT}\nn/dev/ttys000\n");
        assert_eq!(
            find_in_open_files(&open_files, is_rollout),
            Some(PathBuf::from(ROLLOUT))
        );
        assert_eq!(find_in_open_files("p1\nn/dev/null\n", is_rollout), None);
    }

    #[test]
    fn codex_is_busy_only_after_a_recent_write() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000);
        assert!(is_recent(now - Duration::from_secs(2), now));
        assert!(!is_recent(now - Duration::from_secs(60), now));
        assert!(is_recent(now + Duration::from_secs(1), now));
    }
}
