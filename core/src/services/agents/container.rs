//! Run a locally configured Codex command in an existing Linux container.
//! Rex and the Docker client run on the host.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use tokio::process::Command;
use uuid::Uuid;

use super::codex::{self, CodexSession};

/// Server settings for one bind-mounted checkout.
#[derive(Clone, Debug)]
pub struct Container {
    pub repository: PathBuf,
    /// Optional host directory sharing the agent's session files.
    pub sessions: Option<PathBuf>,
    name: String,
    mount: PathBuf,
    launch: Result<Launch, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    command: Vec<String>,
    resume_args: Vec<String>,
    #[serde(default)]
    environment: BTreeMap<String, String>,
}

impl Launch {
    fn parse(value: &str) -> Result<Self, String> {
        let launch: Self = serde_json::from_str(value)
            .map_err(|_| "Set ARC_CODEX_LAUNCH to JSON with command and resume_args arrays")?;
        if launch
            .command
            .first()
            .is_none_or(|name| name.trim().is_empty() || name.starts_with('-'))
        {
            return Err("ARC_CODEX_LAUNCH needs an executable".into());
        }
        for name in launch.environment.keys() {
            if name.is_empty()
                || name.contains('=')
                || matches!(name.as_str(), "GIT_DIR" | "GIT_WORK_TREE" | "ARC_AGENT_ID")
            {
                return Err("Invalid or reserved variable in ARC_CODEX_LAUNCH".into());
            }
        }
        Ok(launch)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mount {
    source: PathBuf,
    destination: PathBuf,
    #[serde(rename = "Type")]
    kind: String,
}

impl Container {
    /// Keep a selected checkout routed to Docker even if its settings are incomplete.
    pub fn configured() -> Option<Self> {
        Self::from_settings(|key| std::env::var(key).ok())
    }

    pub(crate) fn from_settings(get: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            repository: get("ARC_CODEX_REPOSITORY")?.into(),
            sessions: get("ARC_CODEX_SESSIONS")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute()),
            name: get("ARC_CODEX_CONTAINER").unwrap_or_default(),
            mount: get("ARC_CODEX_MOUNT").unwrap_or_default().into(),
            launch: Launch::parse(&get("ARC_CODEX_LAUNCH").unwrap_or_default()),
        })
    }

    async fn docker(&self, args: &[&str]) -> Result<String, String> {
        let output = tokio::time::timeout(
            Duration::from_secs(3),
            Command::new("docker")
                .args(args)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| "Docker timed out".to_string())?
        .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Pin the inspected container ID so a replacement cannot take its place.
    async fn running_id(&self) -> Result<String, String> {
        if self.name.is_empty() || self.name.starts_with('-') {
            return Err("Set ARC_CODEX_CONTAINER to a running container name".into());
        }
        if !self.mount.is_absolute() {
            return Err("Set ARC_CODEX_MOUNT to the absolute path inside the container".into());
        }
        let inspected = self
            .docker(&[
                "inspect",
                "--type",
                "container",
                "--format",
                "{{if .State.Running}}{{.Id}} {{json .Mounts}}{{end}}",
                &self.name,
            ])
            .await?;
        self.checked_id(&inspected)
    }

    fn checked_id(&self, inspected: &str) -> Result<String, String> {
        let (id, mounts) = inspected
            .split_once(' ')
            .ok_or("The development container is stopped")?;
        let mounts: Vec<Mount> =
            serde_json::from_str(mounts).map_err(|_| "Could not read Docker mounts")?;
        if !mounts
            .iter()
            .any(|m| m.kind == "bind" && m.source == self.repository && m.destination == self.mount)
        {
            return Err(
                "The container does not bind the configured checkout at ARC_CODEX_MOUNT".into(),
            );
        }
        Ok(id.to_string())
    }

    /// Run in the linked worktree with Git's absolute paths translated for Linux.
    pub async fn command(
        &self,
        worktree: &Path,
        agent: Uuid,
        resume: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let id = self.running_id().await?;
        let path = tokio::fs::canonicalize(worktree)
            .await
            .map_err(|e| e.to_string())?;
        let git_file = tokio::fs::read_to_string(path.join(".git"))
            .await
            .map_err(|e| e.to_string())?;
        let git_dir = git_file
            .trim_end()
            .strip_prefix("gitdir: ")
            .ok_or("Expected a linked Git worktree")?;
        self.arguments(&id, &path, Path::new(git_dir), agent, resume)
    }

    fn arguments(
        &self,
        id: &str,
        path: &Path,
        git_dir: &Path,
        agent: Uuid,
        resume: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let branch = relative(path, &self.repository.join(".worktrees"))?;
        let metadata = relative(git_dir, &self.repository.join(".git/worktrees"))?;
        let launch = self.launch.as_ref().map_err(Clone::clone)?;
        let worktree = self.mount.join(".worktrees").join(branch);
        let worktree = worktree.to_str().ok_or("Invalid worktree path")?;
        let git_dir = self.mount.join(".git/worktrees").join(metadata);
        let mut args = vec![
            "docker".into(),
            "exec".into(),
            "-it".into(),
            "-w".into(),
            worktree.into(),
            "-e".into(),
            "TERM=xterm-256color".into(),
            "-e".into(),
            format!("ARC_AGENT_ID={agent}"),
            "-e".into(),
            format!("GIT_DIR={}", git_dir.display()),
            "-e".into(),
            format!("GIT_WORK_TREE={worktree}"),
        ];
        for (key, value) in &launch.environment {
            let value = value.replace("{worktree}", worktree);
            args.extend(["-e".into(), format!("{key}={value}")]);
        }
        args.push(id.into());
        args.extend_from_slice(&launch.command);
        if let Some(session) = resume {
            let session = Uuid::parse_str(session).map_err(|_| "Invalid Codex session ID")?;
            args.extend_from_slice(&launch.resume_args);
            args.push(session.to_string());
        }
        Ok(args)
    }

    /// A foreground Docker client alone never authorizes a prompt.
    pub async fn session(&self, agent: Uuid) -> Result<Option<CodexSession>, String> {
        let output = self.inspect_agent(agent, "status").await?;
        let Some(rollout) = output.strip_prefix("codex") else {
            return Ok(None);
        };
        Ok(Some(
            codex::mounted_session(self.sessions.as_deref(), rollout.trim()).await,
        ))
    }

    /// Closing the Docker client can leave its interactive command alive.
    pub async fn stop(&self, agent: Uuid) -> Result<(), String> {
        self.inspect_agent(agent, "stop").await.map(|_| ())
    }

    async fn inspect_agent(&self, agent: Uuid, action: &str) -> Result<String, String> {
        let id = self.running_id().await?;
        let launch = self.launch.as_ref().map_err(Clone::clone)?;
        let program = launch.command[0].rsplit('/').next().unwrap_or_default();
        self.docker(&[
            "exec",
            &id,
            "sh",
            "-c",
            include_str!("container_process.sh"),
            "arc",
            &agent.to_string(),
            action,
            program,
        ])
        .await
    }
}

// Both paths must stay inside this checkout. Neither is a shell argument.
fn relative<'a>(path: &'a Path, parent: &Path) -> Result<&'a str, String> {
    path.strip_prefix(parent)
        .ok()
        .and_then(Path::to_str)
        .filter(|name| !name.is_empty() && !name.split('/').any(|part| part == ".."))
        .ok_or_else(|| "Expected an Arc worktree under the configured repository".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container() -> Container {
        Container::from_settings(|key| {
            Some(
                match key {
                    "ARC_CODEX_REPOSITORY" => "/code/example",
                    "ARC_CODEX_CONTAINER" => "dev",
                    "ARC_CODEX_MOUNT" => "/work space",
                    "ARC_CODEX_LAUNCH" => r#"{"command":["codex"],"resume_args":["resume"]}"#,
                    _ => return None,
                }
                .into(),
            )
        })
        .expect("opted in")
    }

    #[test]
    fn container_codex_uses_local_arguments_and_maps_the_worktree() {
        let agent = Uuid::now_v7();
        let resume = Uuid::now_v7().to_string();
        let mut configured = container();
        configured.launch = Launch::parse(
            r#"{
            "command":["/bin/wrapper","one argument"],
            "resume_args":["--","resume"],
            "environment":{"PROJECT_DIR":"{worktree}"}
        }"#,
        );
        let args = configured
            .arguments(
                "container-id",
                Path::new("/code/example/.worktrees/team/branch"),
                Path::new("/code/example/.git/worktrees/branch2"),
                agent,
                Some(&resume),
            )
            .expect("launch command");
        assert!(args.contains(&format!("ARC_AGENT_ID={agent}")));
        assert!(args.contains(&"GIT_DIR=/work space/.git/worktrees/branch2".to_string()));
        assert!(args.contains(&"GIT_WORK_TREE=/work space/.worktrees/team/branch".to_string()));
        assert!(args.contains(&"PROJECT_DIR=/work space/.worktrees/team/branch".to_string()));
        assert!(
            args.starts_with(
                &[
                    "docker",
                    "exec",
                    "-it",
                    "-w",
                    "/work space/.worktrees/team/branch"
                ]
                .map(String::from)
            )
        );
        assert!(
            args.ends_with(
                &[
                    "container-id",
                    "/bin/wrapper",
                    "one argument",
                    "--",
                    "resume",
                    &resume
                ]
                .map(String::from)
            )
        );
    }

    #[test]
    fn container_codex_requires_the_selected_bind_mount() {
        let config = container();
        let running =
            r#"id [{"Type":"bind","Source":"/code/example","Destination":"/work space"}]"#;
        assert_eq!(config.checked_id(running).as_deref(), Ok("id"));
        for wrong in [
            "",
            &running.replace("example", "other"),
            &running.replace("work space", "other"),
            &running.replace("bind", "volume"),
        ] {
            assert!(config.checked_id(wrong).is_err());
        }
    }

    #[test]
    fn container_codex_rejects_an_invalid_local_command() {
        assert!(Container::from_settings(|_| None).is_none());
        for bad in [
            "",
            "codex",
            r#"{"command":[],"resume_args":[]}"#,
            r#"{"command":["codex"],"resume_args":[],"environment":{"ARC_AGENT_ID":"other"}}"#,
        ] {
            assert!(Launch::parse(bad).is_err());
        }
    }

    #[test]
    fn container_codex_rejects_other_roots_and_invalid_sessions() {
        let args = |path: &str, session| {
            container().arguments(
                "id",
                Path::new(path),
                Path::new("/code/example/.git/worktrees/main"),
                Uuid::nil(),
                session,
            )
        };
        for bad in [
            "/code/example",
            "/code/example2/.worktrees/branch",
            "/code/example/.worktrees/../main",
        ] {
            assert!(args(bad, None).is_err(), "{bad}");
        }
        assert!(args("/code/example/.worktrees/branch", Some("bad;id")).is_err());
        let fresh = args("/code/example/.worktrees/topic", None).expect("fresh session");
        assert!(fresh.ends_with(&["id", "codex"].map(String::from)));
    }

    #[tokio::test]
    async fn container_codex_reads_only_mounted_rollouts() {
        let folder = tempfile::tempdir().expect("sessions");
        let day = folder.path().join("2026/12/24");
        std::fs::create_dir_all(&day).expect("dated directory");
        let id = Uuid::now_v7().to_string();
        let name = format!("rollout-time-{id}.jsonl");
        let metadata = serde_json::json!({"type":"session_meta",
            "payload":{"id":id,"source":"cli"}});
        std::fs::write(day.join(&name), format!("{metadata}\n")).expect("rollout");
        let session =
            codex::mounted_session(Some(folder.path()), &format!("2026/12/24/{name}")).await;
        let unmounted = codex::mounted_session(None, &format!("2026/12/24/{name}")).await;
        assert_eq!(
            unmounted.session_id, None,
            "no metadata to identify the main thread"
        );
        assert_eq!(unmounted.updated_at, None);
        assert_eq!(session.session_id, Some(id));
        assert!(session.busy);
        let outside =
            codex::mounted_session(Some(folder.path()), &format!("2026/../24/{name}")).await;
        assert_eq!(outside.session_id, None);
    }
}
