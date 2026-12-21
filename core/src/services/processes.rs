//! The processes on the server's machine, listed with `ps`, to tell
//! which agent runs in an agent's terminal. Brought over from Code
//! Reviewer's `services/process.rs`; Cursor's `agent` is left out.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::process::Command;

/// Why the processes could not be listed.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProcessesError {
    #[error("could not run ps: {0}")]
    NotRunnable(String),
    #[error("ps failed: {0}")]
    Failed(String),
}

/// One process on the machine.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Process {
    pub pid: u32,
    pub parent_pid: u32,
    pub process_group_id: u32,
    /// The tty's foreground process group.
    pub foreground_process_group_id: u32,
    /// Whether the process is in its tty's foreground process group, the
    /// one that gets keyboard input.
    pub in_foreground: bool,
    /// Like `ttys035`, or `None` for processes without a terminal.
    pub tty: Option<String>,
    /// The `ps` state code, like `S+` or `R`.
    pub state_code: String,
    pub state: ProcessState,
    pub cpu_percent: f32,
    /// A readable program name, like `zsh`, `nvim` or `claude`.
    pub name: String,
    /// The program as `ps` shows it, often a full path.
    pub command: String,
}

/// The first letter of the `ps` state code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProcessState {
    Running,
    Sleeping,
    /// Sleeping for more than about 20 seconds.
    Idle,
    Stopped,
    /// Waiting on the disk or another resource it can't be interrupted from.
    Waiting,
    Zombie,
    Unknown,
}

impl Process {
    /// Claude Code, `claude`.
    pub fn is_claude_code(&self) -> bool {
        self.name.eq_ignore_ascii_case("claude")
    }

    /// OpenAI's Codex CLI. macOS can report its process name as `Codex`.
    pub fn is_codex(&self) -> bool {
        self.name.eq_ignore_ascii_case("codex")
    }
}

/// Every process on the machine.
pub async fn list() -> Result<Vec<Process>, ProcessesError> {
    let output = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,pgid=,tpgid=,tty=,stat=,%cpu=,comm="])
        .output()
        .await
        .map_err(|error| ProcessesError::NotRunnable(error.to_string()))?;
    if !output.status.success() {
        return Err(ProcessesError::Failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_process)
        .collect())
}

fn parse_process(line: &str) -> Option<Process> {
    let mut fields = line.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let parent_pid = fields.next()?.parse().ok()?;
    let process_group_id = fields.next()?.parse().ok()?;
    let foreground_process_group_id = fields.next()?.parse().ok()?;
    let tty = Some(fields.next()?.to_string()).filter(|tty| tty != "??");
    let state_code = fields.next()?.to_string();
    let cpu_percent = fields.next()?.parse().ok()?;
    // The command is last and may contain spaces.
    let command = fields.collect::<Vec<_>>().join(" ");
    if command.is_empty() {
        return None;
    }

    Some(Process {
        pid,
        parent_pid,
        process_group_id,
        foreground_process_group_id,
        in_foreground: process_group_id == foreground_process_group_id,
        tty,
        state: parse_state(&state_code),
        state_code,
        cpu_percent,
        name: program_name(&command),
        command,
    })
}

fn parse_state(state_code: &str) -> ProcessState {
    match state_code.chars().next() {
        Some('R') => ProcessState::Running,
        Some('S') => ProcessState::Sleeping,
        Some('I') => ProcessState::Idle,
        Some('T') => ProcessState::Stopped,
        Some('U' | 'D') => ProcessState::Waiting,
        Some('Z') => ProcessState::Zombie,
        _ => ProcessState::Unknown,
    }
}

/// `-zsh` (a login shell) is `zsh`, and Claude Code's binary, named
/// after its version like `~/.local/share/claude/versions/2.1.309`, is
/// `claude`.
fn program_name(command: &str) -> String {
    if command.contains("/claude/versions/") {
        return "claude".into();
    }
    let base_name = command.rsplit('/').next().unwrap_or(command);
    base_name.trim_start_matches('-').to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A process from a `ps` line, for tests.
    pub(crate) fn process_of(line: &str) -> Process {
        parse_process(line).expect("the line parses")
    }

    #[test]
    fn processes_parse_ps_lines() {
        let process = process_of(
            "39100 45306 39100 39100 ttys035  Ss+   17.0 /Users/me/.local/share/claude/versions/2.1.309",
        );
        assert_eq!(process.pid, 39100);
        assert_eq!(process.tty.as_deref(), Some("ttys035"));
        assert_eq!(process.state, ProcessState::Sleeping);
        assert_eq!(process.cpu_percent, 17.0);
        assert_eq!(process.name, "claude");
        assert!(process.in_foreground);
        assert!(process.is_claude_code());

        let shell = process_of("45380 45306 45380 96377 ttys008  Ss     0.0 -zsh");
        assert_eq!(shell.name, "zsh");
        assert!(!shell.is_claude_code());
        assert!(!shell.in_foreground);

        let daemon = process_of("  1     0     1     0 ??       Ss     0.3 /sbin/launchd");
        assert_eq!(daemon.tty, None);
        assert_eq!(daemon.name, "launchd");

        let codex = process_of(
            "61200 61199 61199 61199 ttys004 S+ 1.0 \
             /opt/homebrew/lib/node_modules/@openai/codex/vendor/aarch64-apple-darwin/codex/codex",
        );
        assert_eq!(codex.name, "codex");
        assert!(codex.is_codex());
    }

    #[test]
    fn processes_recognize_agent_names() {
        for (command, claude, codex) in [
            ("claude", true, false),
            ("Claude", true, false),
            ("codex", false, true),
            ("Codex", false, true),
            ("/opt/homebrew/bin/codex", false, true),
            ("claude-helper", false, false),
            ("codex-helper", false, false),
            ("node", false, false),
        ] {
            let process = process_of(&format!("35481 34713 35481 35481 ttys014 S+ 1.0 {command}"));
            assert_eq!(process.is_claude_code(), claude, "Claude: {command}");
            assert_eq!(process.is_codex(), codex, "Codex: {command}");
        }
    }

    #[test]
    fn processes_keep_spaces_in_commands() {
        let process = process_of("5 1 5 0 ?? R 1.5 /Applications/My App.app/Contents/MacOS/My App");
        assert_eq!(process.state, ProcessState::Running);
        assert_eq!(process.name, "My App");
    }

    #[tokio::test]
    async fn processes_list_includes_this_test() {
        let listed = list().await.expect("listed");
        assert!(
            listed
                .iter()
                .any(|process| process.pid == std::process::id())
        );
    }
}
