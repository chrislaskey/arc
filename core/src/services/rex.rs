//! The local Rex server, through the Rex CLI: its terminals, the program
//! in the foreground of each, new sessions and prompts typed into them.
//! Brought over from Code Reviewer's `services/rex.rs`, as a client
//! with the CLI's path, so tests can give it a stand-in.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// The CLI inside the app, used when `rex` isn't on the PATH, as for an
/// app launched from Finder.
const BUNDLED_CLI: &str =
    "/Applications/Rex.app/Contents/Helpers/Rex Server.rex/Contents/MacOS/rex";
/// The CLI the Rex server installs, under the person's home.
const INSTALLED_CLI: &str = "Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex";
/// The creator of Rex's terminal blocks.
const TERMINAL_CREATOR: &str = "com.superlogical.terminal";
/// Variables Rex sets in its own terminals. The CLI scopes `-b` to the
/// session they name, so a server started in a Rex terminal could not
/// reach the blocks of the sessions it creates.
const SESSION_VARIABLES: [&str; 2] = ["REX_BLOCK", "REX_SESSION"];

/// Why Rex did not do what it was asked.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RexError {
    #[error("could not run Rex: {0}")]
    NotRunnable(String),
    #[error("Rex failed: {0}")]
    Failed(String),
    #[error("invalid Rex response: {0}")]
    InvalidResponse(String),
    #[error("Rex created a session with no terminal")]
    NoTerminal,
    #[error("the prompt contains terminal control characters")]
    ControlCharacters,
    #[error("the agent exited before the prompt was submitted")]
    AgentExited,
}

/// A terminal block in a Rex session, with the labels the Rex app shows.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Terminal {
    pub block_id: String,
    pub session_id: String,
    pub session_label: String,
    /// The label of the window (tab) the terminal is in.
    pub window_label: String,
}

/// The program currently receiving input in a terminal block.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Foreground {
    pub pid: u32,
    pub name: String,
    pub cwd: String,
}

/// A session Rex created, with the terminal it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTerminal {
    pub session_id: String,
    pub block_id: String,
}

#[derive(Deserialize)]
struct Server {
    host_id: String,
}

#[derive(Deserialize)]
struct Sessions {
    sessions: Vec<SessionId>,
}

#[derive(Deserialize)]
struct SessionId {
    session_id: String,
}

#[derive(Deserialize)]
struct SessionLayout {
    session_id: String,
    label: String,
    windows: Vec<Window>,
}

#[derive(Deserialize)]
struct Window {
    label: String,
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
struct Layer {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    block_id: String,
    host_id: String,
    creator_name: String,
}

#[derive(Deserialize)]
struct Process {
    foreground: Option<Foreground>,
}

#[derive(Deserialize)]
struct CreatedSession {
    session_id: String,
    initial_windows: Vec<CreatedWindow>,
}

#[derive(Deserialize)]
struct CreatedWindow {
    block_ids: Vec<String>,
}

#[derive(Deserialize)]
struct Clients {
    clients: Vec<Client>,
}

#[derive(Deserialize)]
struct Client {
    client_id: String,
    info: Option<ClientInfo>,
    connection_state: String,
}

#[derive(Deserialize)]
struct ClientInfo {
    kind: String,
}

/// A Rex client: the CLI it runs.
#[derive(Clone, Debug)]
pub struct Rex {
    program: PathBuf,
}

impl Rex {
    /// The Rex CLI at `program`.
    pub fn new(program: impl Into<PathBuf>) -> Rex {
        Rex {
            program: program.into(),
        }
    }

    /// The Rex installed on this machine: the app's CLI, the server's,
    /// or `rex` on the PATH; `None` when Rex isn't installed.
    pub fn find() -> Option<Rex> {
        let installed = std::env::var_os("HOME").map(|home| Path::new(&home).join(INSTALLED_CLI));
        let known = [Some(PathBuf::from(BUNDLED_CLI)), installed];
        let on_path = std::env::var_os("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    .map(|directory| directory.join("rex"))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        known
            .into_iter()
            .flatten()
            .chain(on_path)
            .find(|cli| cli.is_file())
            .map(Rex::new)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        for variable in SESSION_VARIABLES {
            command.env_remove(variable);
        }
        command
            .args(["--autostart=false", "--timeout", "3s"])
            .args(args)
            .kill_on_drop(true);
        command
    }

    async fn run(&self, args: &[&str]) -> Result<Vec<u8>, RexError> {
        let output = self
            .command(args)
            .output()
            .await
            .map_err(|error| RexError::NotRunnable(error.to_string()))?;
        if !output.status.success() {
            return Err(RexError::Failed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }
        Ok(output.stdout)
    }

    async fn read<T: DeserializeOwned>(&self, args: &[&str]) -> Result<T, RexError> {
        serde_json::from_slice(&self.run(args).await?)
            .map_err(|error| RexError::InvalidResponse(error.to_string()))
    }

    /// The terminals on this machine, in every Rex session. A session
    /// closed while it's being read is left out.
    pub async fn list_terminals(&self) -> Result<Vec<Terminal>, RexError> {
        let server: Server = self.read(&["whoami", "--json"]).await?;
        let sessions: Sessions = self.read(&["ls", "--json"]).await?;
        let mut layouts = Vec::new();
        for session in &sessions.sessions {
            let args = ["session", "inspect", &session.session_id, "--json"];
            layouts.push(self.read::<SessionLayout>(&args).await);
        }
        let mut terminals = Vec::new();
        for layout in layouts {
            let layout = match layout {
                Ok(layout) => layout,
                Err(error) => {
                    tracing::debug!(%error, "Skipping a Rex session that couldn't be read");
                    continue;
                }
            };
            for window in &layout.windows {
                let blocks = window.layers.iter().flat_map(|layer| &layer.blocks);
                terminals.extend(
                    blocks
                        .filter(|block| {
                            block.host_id == server.host_id
                                && block.creator_name == TERMINAL_CREATOR
                        })
                        .map(|block| Terminal {
                            block_id: block.block_id.clone(),
                            session_id: layout.session_id.clone(),
                            session_label: layout.label.clone(),
                            window_label: window.label.clone(),
                        }),
                );
            }
        }
        Ok(terminals)
    }

    /// The foreground process of a terminal block, or `None` when nothing
    /// runs in it, as after its program exited.
    pub async fn get_foreground(&self, block_id: &str) -> Result<Option<Foreground>, RexError> {
        Ok(self
            .read::<Process>(&["block", "call", "-b", block_id, "process"])
            .await?
            .foreground)
    }

    /// Creates a session labeled `label`, with one window labeled
    /// `window_label` holding a terminal running the person's shell in
    /// `directory`, with the `environment` variables set.
    pub async fn create_session(
        &self,
        label: &str,
        window_label: &str,
        directory: &str,
        environment: &[(&str, &str)],
    ) -> Result<NewTerminal, RexError> {
        self.create_session_with_command(label, window_label, directory, environment, &[])
            .await
    }

    /// A direct command owns its block until it exits. No shell can
    /// receive a late agent prompt after the command has exited.
    pub(crate) async fn create_session_with_command(
        &self,
        label: &str,
        window_label: &str,
        directory: &str,
        environment: &[(&str, &str)],
        command: &[String],
    ) -> Result<NewTerminal, RexError> {
        let variables: Vec<String> = environment
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        let mut args = vec!["new", label, "--cwd", directory, "--window", window_label];
        for variable in &variables {
            args.extend(["--env", variable.as_str()]);
        }
        args.push("--json");
        if !command.is_empty() {
            args.extend(["--shell=none", "--"]);
            args.extend(command.iter().map(String::as_str));
        }
        let created: CreatedSession = self.read(&args).await?;
        let block_id = created
            .initial_windows
            .into_iter()
            .flat_map(|window| window.block_ids)
            .next()
            .ok_or(RexError::NoTerminal)?;
        Ok(NewTerminal {
            session_id: created.session_id,
            block_id,
        })
    }

    /// Opens a window (a tab) labeled `label` in the session
    /// `session_id`, or in the one Rex picks without it, running `command`
    /// in `directory`.
    pub async fn create_window(
        &self,
        session_id: Option<&str>,
        label: &str,
        directory: &str,
        command: &[String],
    ) -> Result<(), RexError> {
        let mut args = vec!["window", "new", label, "--cwd", directory];
        if let Some(session_id) = session_id {
            args.extend(["-s", session_id]);
        }
        args.push("--");
        args.extend(command.iter().map(String::as_str));
        self.run(&args).await?;
        Ok(())
    }

    /// Types `text` into a terminal and presses Enter.
    pub async fn send_command(&self, block_id: &str, text: &str) -> Result<(), RexError> {
        self.run(&["send", "-b", block_id, text]).await?;
        self.run(&["send-key", "-b", block_id, "enter"]).await?;
        Ok(())
    }

    /// Ends a session and every program running in it.
    pub async fn kill_session(&self, session_id: &str) -> Result<(), RexError> {
        self.run(&["kill", session_id]).await?;
        Ok(())
    }

    /// Shows a session in every connected Rex app and brings the Rex app
    /// to the front. Returns how many showed it. When none did and a Rex
    /// app refused, returns its error, such as Remote Control being off
    /// in its settings.
    pub async fn show_session(&self, session_id: &str) -> Result<usize, RexError> {
        let clients: Clients = self.read(&["client", "ls", "--json"]).await?;
        let apps = clients.clients.iter().filter(|client| {
            client.connection_state == "connected"
                && client.info.as_ref().is_some_and(|info| info.kind == "app")
        });
        let argument = format!("session_id={session_id}");
        let argument = argument.as_str();
        let mut shown = Vec::new();
        for app in apps {
            let args = ["-C", &app.client_id, "do", "session.select", argument];
            shown.push(self.run(&args).await);
        }
        let mut count = 0;
        let mut last_error = None;
        for result in shown {
            match result {
                Ok(_) => count += 1,
                Err(error) => {
                    tracing::debug!(%error, "A Rex app didn't show the session");
                    last_error = Some(error);
                }
            }
        }
        match (count, last_error) {
            (0, Some(error)) => Err(error),
            _ => {
                bring_app_to_front().await;
                Ok(count)
            }
        }
    }

    /// Pastes one prompt and submits it to the foreground agent, the
    /// process `pid`.
    pub async fn send_prompt(
        &self,
        block_id: &str,
        prompt: &str,
        pid: u32,
    ) -> Result<(), RexError> {
        if prompt
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(RexError::ControlCharacters);
        }
        let paste = format!("\x1b[200~{prompt}\x1b[201~");
        let mut child = self
            .command(&["send", "-b", block_id])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| RexError::NotRunnable(error.to_string()))?;
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| RexError::NotRunnable("Rex did not open its input".to_string()))?;
        input
            .write_all(paste.as_bytes())
            .await
            .map_err(|error| RexError::Failed(error.to_string()))?;
        drop(input);
        let output = child
            .wait_with_output()
            .await
            .map_err(|error| RexError::Failed(error.to_string()))?;
        if !output.status.success() {
            return Err(RexError::Failed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }
        tokio::time::sleep(super::tmux::paste_settle_time(prompt)).await;
        if self
            .get_foreground(block_id)
            .await?
            .is_none_or(|process| process.pid != pid)
        {
            return Err(RexError::AgentExited);
        }
        self.run(&["send-key", "-b", block_id, "enter"]).await?;
        Ok(())
    }
}

/// Activates the Rex app, as clicking its Dock icon does.
async fn bring_app_to_front() {
    if cfg!(target_os = "macos")
        && let Err(error) = Command::new("open").args(["-a", "Rex"]).status().await
    {
        tracing::debug!(%error, "Bringing Rex to the front failed");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A stand-in for the Rex CLI: a script that logs each call's
    /// arguments, one line each, and answers `new` with a session.
    pub(crate) struct FakeRex {
        pub(crate) rex: Rex,
        pub(crate) log: PathBuf,
        _folder: tempfile::TempDir,
    }

    impl FakeRex {
        pub(crate) fn start() -> FakeRex {
            use std::os::unix::fs::PermissionsExt;
            let folder = tempfile::tempdir().expect("a folder");
            let log = folder.path().join("calls.log");
            let script = folder.path().join("rex");
            let body = format!(
                "#!/bin/sh\nprintf '%s\\0' \"$@\" >> '{}'\nprintf '\\0' >> '{}'\ncase \"$*\" in\n  *' new '*) echo '{{\"session_id\":\"session-1\",\"initial_windows\":[{{\"block_ids\":[\"block-1\"]}}]}}' ;;\nesac\n",
                log.display(),
                log.display()
            );
            std::fs::write(&script, body).expect("the script");
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("runnable");
            FakeRex {
                rex: Rex::new(script),
                log,
                _folder: folder,
            }
        }

        /// The calls made, one line each.
        pub(crate) fn calls(&self) -> Vec<String> {
            self.arguments()
                .into_iter()
                .map(|args| args.join(" "))
                .collect()
        }

        /// Each call's arguments, preserving multiline text and argument boundaries.
        pub(crate) fn arguments(&self) -> Vec<Vec<String>> {
            std::fs::read_to_string(&self.log)
                .unwrap_or_default()
                .split("\0\0")
                .filter(|call| !call.is_empty())
                .map(|call| call.split('\0').map(str::to_string).collect())
                .collect()
        }
    }

    #[tokio::test]
    async fn rex_create_session_and_send_command() {
        let fake = FakeRex::start();
        let created = fake
            .rex
            .create_session("arc-claude-1", "PORT=4001", "/tmp", &[("PORT", "4001")])
            .await
            .expect("a session");
        fake.rex
            .send_command(&created.block_id, "claude")
            .await
            .expect("sent");
        fake.rex.kill_session("session-1").await.expect("killed");

        assert_eq!(
            created,
            NewTerminal {
                session_id: "session-1".to_string(),
                block_id: "block-1".to_string(),
            }
        );
        assert_eq!(
            fake.calls(),
            [
                "--autostart=false --timeout 3s new arc-claude-1 --cwd /tmp --window PORT=4001 --env PORT=4001 --json",
                "--autostart=false --timeout 3s send -b block-1 claude",
                "--autostart=false --timeout 3s send-key -b block-1 enter",
                "--autostart=false --timeout 3s kill session-1",
            ]
        );
    }

    #[test]
    fn rex_command_clears_the_terminal_it_was_started_in() {
        let command = Rex::new("rex").command(&["ls"]);
        let removed: Vec<_> = command
            .as_std()
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(removed, SESSION_VARIABLES);
    }

    #[tokio::test]
    async fn rex_send_prompt_refuses_control_characters() {
        let fake = FakeRex::start();
        let sent = fake.rex.send_prompt("block-1", "stop\x03", 1).await;
        assert_eq!(sent, Err(RexError::ControlCharacters));
        assert!(fake.calls().is_empty());
    }
}
