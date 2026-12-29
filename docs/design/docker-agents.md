# Docker agents with Rex

Arc can run Codex in an existing Linux container for one repository.
The desktop app talks to the Arc server. The server creates Git worktrees
and opens Rex terminals on the host. Each terminal runs Docker directly.
Other repositories and Claude keep their usual launch behavior.

## Before you start

* Run the Arc server and Rex on the machine that owns the Git checkout.
  The server and Rex need the Docker CLI on their paths and access to the
  same Docker daemon.
* Start your development container yourself. Bind the main checkout into
  the container at a writable, absolute path. The mount must include
  `.git` and `.worktrees`. Arc never starts or stops the container.
* Install and authenticate Codex in the container. The Linux process
  checks use `/proc`, `sh`, procps `ps`, GNU `grep` and `readlink`.
* Use a private, trusted development environment. The selected command
  inherits the container's permissions and can edit bind-mounted files.
  Keep credentials out of launch arguments, environment overrides and Git.

## Local configuration

In the Arc checkout, add the following to `mise.local.toml`. Git and
the Docker build context ignore this file. Replace the sample checkout,
container name and mount with your own. Use an absolute host path for
the main checkout. The mount is its path inside the container.

```toml
[env]
HOST = "127.0.0.1"
TRIAL_USERS_MAX = "0"
ARC_CODEX_REPOSITORY = "/home/developer/projects/example"
ARC_CODEX_CONTAINER = "example-dev"
ARC_CODEX_MOUNT = "/workspace"
# Optional host path to the shared Codex sessions directory
ARC_CODEX_SESSIONS = "/home/developer/agent-data/sessions"
ARC_CODEX_LAUNCH = '{"command":["codex"],"resume_args":["resume"]}'
```

The launch setting is JSON. Each element of `command` is one argument.
The first is the executable inside the container. Arc passes the list
directly to Docker. To continue a saved session, Arc appends
`resume_args` and the session UUID. Arc then appends Codex's artifact
and plan instructions, and the initial prompt when starting a plan.
A wrapper can supply its own flags and argument separator. Put the
separator at the end of `command`, so it applies to fresh sessions too.
For example, a wrapper that takes `--` before Codex's arguments uses
`"command": ["/bin/wrapper", "--"]` with `"resume_args": ["resume"]`.

The optional `environment` object maps variable
names to strings. In those values, `{worktree}` expands to the project's
absolute path inside the container. Arc supplies `GIT_DIR`,
`GIT_WORK_TREE` and `ARC_AGENT_ID` itself.
It also supplies the project's `PORT`, `ARC_ARTIFACTS_DIRECTORY`, and
`ARC_AGENT_INSTRUCTIONS`; local overrides cannot replace these values.

For example, to select a Codex profile, replace only the launch setting.

```toml
ARC_CODEX_LAUNCH = '''
{
  "command": ["codex", "--profile", "development"],
  "resume_args": ["resume"],
  "environment": {"PROJECT_DIR": "{worktree}"}
}
'''
```

## Run and check

1. Review and trust your own local mise configuration. From the Arc
   checkout, run `mise exec -- ./bin/dev web desktop`. Restart both
   processes after changing settings. Keep `HOST` on loopback and leave
   network forwarding disabled. The Vite development proxy binds to
   localhost when the repository override is present.
2. Sign in through the desktop app. On a new password-only server,
   `mise exec -- cargo run -p app_web -- accounts users create you@example.com`
   creates an account and prompts for a password. The agent endpoints
   still require a bearer token. A browser cookie alone cannot launch
   an agent or send it a prompt.
3. In **Settings → Projects**, add the same host checkout path. In
   **New project**, choose **Codex** and **Rex**. Arc creates a real
   branch and linked worktree. Use **Open › Open in Rex** to check the
   directory and handle any prompts from Codex.
4. Use **Stop** in Arc when finished. Closing only the Rex window can
   leave a process running in Docker. Arc uses the agent ID to identify
   its own processes.

Arc checks the running container and bind mount before opening the
terminal. If the configured container is stopped, missing or mounts
another checkout, correct the setup and retry. Arc will not switch
to a host command for the selected repository. Selecting tmux for that
repository's Codex agents returns an error.

A branch named `topic` runs under `/workspace/.worktrees/topic` in this
example. Arc translates the host Git metadata path for that session.
The artifacts directory must be inside the configured checkout; Arc
translates its path and checkout paths in the saved initial prompt to
the container mount. Host launches keep their host paths and need no
Docker configuration. An unreadable initial prompt fails before a
terminal is created. A successful terminal launch means its command
was accepted; handle trust or authentication prompts in Rex if Codex
has not started processing the prompt yet.
For message history and busy status, share the container's Codex
`sessions` directory with the host and point `ARC_CODEX_SESSIONS` at
the host side. Keep this directory private and outside version control.
Codex can keep its main thread and subagents' rollouts open in the same
process. Arc reads each rollout's session metadata and selects the main
CLI thread, rather than the first open file. When several main threads
are open, the one written to last wins. Reviewer messages in the main
transcript show as notes with their sender and recipient.
Without that setting, Arc can still run the terminal and resume the
session, whose ID it reads from the rollout's name when only one rollout
is open. With subagents open too, it has no metadata to choose by, so it
finds no session ID. Codex may create the rollout only after the first
prompt.

To restore host launches, remove the `ARC_CODEX_*` settings and restart.
