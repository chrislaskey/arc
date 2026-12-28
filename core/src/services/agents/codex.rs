//! Where OpenAI's Codex CLI keeps an agent's rollout, and whether it is
//! busy or idle. Codex picks its own session id and names its rollout
//! after it: `sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl`.
//! A running Codex is found with the main thread's rollout among the files
//! its process has open, read with `lsof`. Session metadata distinguishes
//! the main thread from its subagents, and the newest main one wins. It is
//! busy when that rollout was
//! written to in the last few seconds, since Codex reports no status. From Code Reviewer's
//! `services/agents/codex.rs` and `recent_writes.rs`, without their cache
//! of open files and without Codex's local server.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

const ROLLOUT_PREFIX: &str = "rollout-";
const ROLLOUT_EXTENSION: &str = ".jsonl";
const SESSIONS_DIRECTORY: &str = "sessions";
/// A session id is a UUID, like `5973b6c0-94b8-487b-a530-2aeb6098ae0e`.
const SESSION_ID_LENGTH: usize = 36;
/// A bit more than the pages' refresh interval, so a refresh doesn't
/// fall between two writes.
const BUSY_WINDOW: Duration = Duration::from_secs(10);
/// The most of a rollout read for its first line, the session metadata.
/// That line carries Codex's instructions, which can be long, so this is
/// far more than it needs, yet never a whole long rollout.
const MAX_SESSION_META_BYTES: u64 = 16 * 1024 * 1024;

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
    let rollouts = rollouts_in_open_files(&open_files);
    let rollout = main_rollout(&rollouts).await?;
    Some(session_for_rollout(&rollout).await)
}

/// The main CLI thread among a process's open rollouts, the one written
/// to last when there are several, as when an old one is still open.
/// Subagents run in the same process and can have the same working
/// directory, so they are told apart by their metadata.
async fn main_rollout(rollouts: &[PathBuf]) -> Option<PathBuf> {
    let mut seen = HashSet::new();
    let mut newest: Option<(Option<SystemTime>, PathBuf)> = None;
    for path in rollouts {
        if !seen.insert(path) || !is_main_rollout(path).await {
            continue;
        }
        let modified = tokio::fs::metadata(path)
            .await
            .ok()
            .and_then(|metadata| metadata.modified().ok());
        if newest.as_ref().is_none_or(|(newest, _)| modified > *newest) {
            newest = Some((modified, path.clone()));
        }
    }
    newest.map(|(_, path)| path)
}

/// Whether the rollout's first line says it is a main CLI thread.
async fn is_main_rollout(path: &Path) -> bool {
    let Ok(file) = tokio::fs::File::open(path).await else {
        return false;
    };
    let mut first_line = String::new();
    if BufReader::new(file.take(MAX_SESSION_META_BYTES))
        .read_line(&mut first_line)
        .await
        .is_err()
    {
        return false;
    }
    serde_json::from_str::<Value>(&first_line)
        .is_ok_and(|metadata| is_main_session(&metadata, path))
}

fn is_main_session(metadata: &Value, path: &Path) -> bool {
    if metadata.get("type").and_then(Value::as_str) != Some("session_meta") {
        return false;
    }
    let Some(payload) = metadata.get("payload") else {
        return false;
    };
    let Some(session_id) = session_id_of(path) else {
        return false;
    };
    payload.get("id").and_then(Value::as_str) == Some(session_id.as_str())
        && payload.get("parent_thread_id").is_none_or(Value::is_null)
        && payload
            .get("agent_path")
            .is_none_or(|path| path.is_null() || path.as_str() == Some("/root"))
        && payload
            .get("source")
            .is_none_or(|source| source.as_str() == Some("cli"))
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

/// The main rollout among dates and filenames under the configured mount.
/// Docker's process ID belongs to Linux and cannot be passed to the host's
/// lsof. Without the mount there is no metadata to read, so the session id
/// comes from the name, when only one rollout is open.
pub(super) async fn mounted_session(sessions: Option<&Path>, relatives: &str) -> CodexSession {
    let session = CodexSession {
        session_id: None,
        busy: false,
        updated_at: None,
    };
    let relatives: Vec<&str> = relatives
        .lines()
        .filter(|relative| is_mounted_rollout(relative))
        .collect();
    let Some(sessions) = sessions else {
        return match relatives.as_slice() {
            [only] => CodexSession {
                session_id: session_id_of(Path::new(only)),
                ..session
            },
            _ => session,
        };
    };
    let rollouts: Vec<PathBuf> = relatives
        .iter()
        .map(|relative| sessions.join(relative))
        .collect();
    match main_rollout(&rollouts).await {
        Some(rollout) => session_for_rollout(&rollout).await,
        None => session,
    }
}

/// Whether `relative` is `<year>/<month>/<day>/rollout-…jsonl`, and
/// nothing that could reach out of the mount.
fn is_mounted_rollout(relative: &str) -> bool {
    let mut parts = relative.split('/');
    for length in [4, 2, 2] {
        if !parts
            .next()
            .is_some_and(|part| part.len() == length && part.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
    }
    if !parts.next().is_some_and(is_rollout_name) {
        return false;
    }
    if parts.next().is_some() {
        return false;
    }
    true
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

fn rollouts_in_open_files(open_files: &str) -> Vec<PathBuf> {
    open_files
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .filter(|path| is_rollout(path))
        .map(PathBuf::from)
        .collect()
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
            rollouts_in_open_files(&open_files),
            vec![PathBuf::from(ROLLOUT)]
        );
        let child = ROLLOUT.replace("5973b6c0", "11111111");
        let open_files = format!("p55812\nn{child}\nn{ROLLOUT}\n");
        assert_eq!(
            rollouts_in_open_files(&open_files),
            vec![PathBuf::from(child), PathBuf::from(ROLLOUT)]
        );
        assert!(rollouts_in_open_files("p1\nn/dev/null\n").is_empty());
    }

    fn write_rollout(directory: &Path, id: &str, source: Value) -> PathBuf {
        let path = directory.join(format!("rollout-time-{id}.jsonl"));
        let metadata = serde_json::json!({
            "type": "session_meta",
            "payload": {"id": id, "cwd": "/repo", "source": source}
        });
        std::fs::write(&path, format!("{metadata}\n")).expect("rollout metadata");
        path
    }

    #[tokio::test]
    async fn codex_selects_the_main_thread_when_subagents_open_first() {
        let directory = tempfile::tempdir().expect("rollouts");
        let main = write_rollout(
            directory.path(),
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!("cli"),
        );
        let child = write_rollout(
            directory.path(),
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!({"subagent":{"thread_spawn":{"parent_thread_id":
                session_id_of(&main), "agent_path":"/root/review"}}}),
        );
        for paths in [
            vec![child.clone(), main.clone()],
            vec![main.clone(), child.clone()],
            vec![child, main.clone(), main.clone()],
        ] {
            assert_eq!(main_rollout(&paths).await, Some(main.clone()));
        }
    }

    #[tokio::test]
    async fn codex_refuses_subagent_only_and_unreadable_rollouts_and_takes_the_newest_main() {
        let directory = tempfile::tempdir().expect("rollouts");
        let child = write_rollout(
            directory.path(),
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!({"subagent":"review"}),
        );
        let malformed = directory
            .path()
            .join(format!("rollout-time-{}.jsonl", uuid::Uuid::now_v7()));
        std::fs::write(&malformed, "{\"type\":\"session_meta\"").expect("partial metadata");
        assert_eq!(
            main_rollout(&[child, malformed, directory.path().join("missing")]).await,
            None
        );
        let first = write_rollout(
            directory.path(),
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!("cli"),
        );
        let second = write_rollout(
            directory.path(),
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!("cli"),
        );
        let older = SystemTime::now() - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&first)
            .expect("rollout")
            .set_modified(older)
            .expect("set modified");
        for paths in [
            vec![first.clone(), second.clone()],
            vec![second.clone(), first.clone()],
        ] {
            assert_eq!(main_rollout(&paths).await, Some(second.clone()));
        }
    }

    #[tokio::test]
    async fn codex_selects_only_valid_mounted_main_rollouts() {
        let directory = tempfile::tempdir().expect("sessions mount");
        let day = directory.path().join("2026/12/28");
        std::fs::create_dir_all(&day).expect("dated directory");
        let main = write_rollout(
            &day,
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!("cli"),
        );
        let child = write_rollout(
            &day,
            &uuid::Uuid::now_v7().to_string(),
            serde_json::json!({"subagent":{"thread_spawn":{"parent_thread_id":
                session_id_of(&main)}}}),
        );
        let relative = |path: &Path| {
            path.strip_prefix(directory.path())
                .expect("mounted")
                .to_str()
                .expect("utf8")
                .to_string()
        };
        let candidates = format!(
            "{}\n{}\n2026/../28/{}\n{}\n",
            relative(&child),
            relative(&main),
            main.file_name().expect("filename").to_str().expect("utf8"),
            main.display()
        );
        let session = mounted_session(Some(directory.path()), &candidates).await;
        assert_eq!(session.session_id, session_id_of(&main));
        assert!(session.busy);
        assert_eq!(
            mounted_session(Some(directory.path()), &relative(&child))
                .await
                .session_id,
            None
        );
        assert_eq!(
            mounted_session(None, &candidates).await.session_id,
            None,
            "several open, unmounted: no metadata to choose by"
        );
        let unmounted = mounted_session(None, &relative(&main)).await;
        assert_eq!(unmounted.session_id, session_id_of(&main), "the only one");
        assert!(!unmounted.busy);
    }

    #[tokio::test]
    async fn codex_reads_long_session_metadata() {
        let directory = tempfile::tempdir().expect("rollouts");
        let id = uuid::Uuid::now_v7().to_string();
        let path = directory.path().join(format!("rollout-time-{id}.jsonl"));
        let metadata = serde_json::json!({
            "type": "session_meta",
            "payload": {"id": id, "source": "cli", "instructions": "x".repeat(1024 * 1024)}
        });
        std::fs::write(&path, format!("{metadata}\n")).expect("rollout metadata");
        assert_eq!(main_rollout(std::slice::from_ref(&path)).await, Some(path));
    }

    #[test]
    fn codex_checks_metadata_identity_and_legacy_main_threads() {
        let metadata = serde_json::json!({"type":"session_meta","payload":{
            "id":"5973b6c0-94b8-487b-a530-2aeb6098ae0e"}});
        assert!(is_main_session(&metadata, Path::new(ROLLOUT)));
        for (key, value) in [
            ("id", serde_json::json!("other")),
            ("source", serde_json::json!("exec")),
            ("parent_thread_id", serde_json::json!("parent")),
            ("agent_path", serde_json::json!("/root/review")),
        ] {
            let mut invalid = metadata.clone();
            invalid["payload"][key] = value;
            assert!(!is_main_session(&invalid, Path::new(ROLLOUT)), "{key}");
        }
    }

    #[test]
    fn codex_is_busy_only_after_a_recent_write() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000);
        assert!(is_recent(now - Duration::from_secs(2), now));
        assert!(!is_recent(now - Duration::from_secs(60), now));
        assert!(is_recent(now + Duration::from_secs(1), now));
    }
}
