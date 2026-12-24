# Arc: agents (plan)

Status: built, all eleven steps (2026-12-20); see "Built" below, with
each step's deviations from the plan, and "Ideas" for what could come
next. Its questions are answered (2026-12-20). It covers the
Agents pages of a project (index, show, new), modeled on Code Reviewer's
sessions pages, which are the same idea. The decisions it builds on are
in `arc-projects-and-review.md` ("Agents" and "Terminals for agents").
Items marked **Question** need the user's answer before they are built.

## Built

- **Step 1, table and New** (2026-12-20). `app_agents`, an online table
  (`core/src/app/agents.rs`, `core/src/data/app_agents/`). Create starts
  a tmux session in the project's worktree on the server's machine, with
  `PORT` set, and types `claude --session-id <id>` (or `codex`) into its
  login shell, then writes the row. `/projects/:id/agents` lists the
  stored agents; `/projects/:id/agents/new` has Agent and Name.
  `GET` and `POST /api/projects/:id/agents` (the POST takes the bearer
  token alone, as it starts a terminal); Tauri commands `agents_list`
  and `agents_create`. Brought over: `services/tmux.rs` (errors as
  `TmuxError`), and the shell and tmux detection, now
  `services/login_shells.rs` and `Tmux::detect`.

- **Step 2, Rex** (2026-12-20). New agent has a Terminal field: Rex
  first when the server has it, else tmux, from
  `GET /api/agents/terminals` (`agents_terminals_list`). A Rex agent
  keeps Rex's session id and block id. `services/rex.rs` from Code
  Reviewer, as a `Rex` client with the CLI's path.

- **Step 3, status** (2026-12-20). `core/src/app/agents_statuses.rs`
  looks up each agent's status: its terminal by the stored ids (tmux's
  panes, or Rex's terminals and the block's foreground), the `claude` or
  `codex` process on it (`services/processes.rs`), and Claude Code's
  status file `~/.claude/sessions/<pid>.json`
  (`services/agents/claude_code.rs`). `GET
  /api/projects/:id/agents/statuses` (`agents_statuses_list`). The
  Agents page and the overview's Agents panel show it, asked again every
  2 seconds while visible.

- **Step 4, the agent's page** (2026-12-20).
  `/projects/:id/agents/:agent_id` shows a status bar (status, agent,
  terminal, port, session, how full the context is) and the messages
  read from Claude Code's transcript
  (`core/src/app/agents_messages.rs`, `GET /api/agents/:id/messages`,
  `agents_messages_list`), asked again every 2 seconds while visible.
  `agents::get` (`GET /api/agents/:id`, `agents_get`). The index rows
  open it and show the start of the last message; New agent opens it.
  Brought over: `services/agents/messages.rs` and
  `claude_code_transcript.rs` (Code Reviewer's `chat.rs` and
  `claude_code_chat.rs`), and `ChatMessage` as `AgentMessage`.

- **Step 5, prompts** (2026-12-20). The prompt form below the messages
  types the prompt into the agent's terminal: pasted into its tmux pane,
  or sent to its Rex block once its process is still the agent
  (`core/src/app/agents_prompts.rs`, `POST /api/agents/:id/prompts`,
  `agents_prompts_create`). Images pasted, dropped or picked are saved
  in the project's artifacts directory, in `prompt-images/`, made then
  (`agents_prompt_images.rs`, `POST /api/agents/:id/prompt_images`),
  and their paths put in the prompt. Show in terminal brings the
  terminal to the front on the server's machine
  (`agents_terminal_windows.rs`, `POST /api/agents/:id/terminal_window`).
  The unsent prompt is kept on the device per agent. Brought over:
  `services/terminal_app.rs`, `PromptForm`, `prompt_images.js` and
  `prompt_draft.js` (as `prompt_drafts.js`).

- **Step 6, Codex** (2026-12-20). A running Codex is found by the
  rollout its process has open (`lsof`), which names its session id;
  it is busy when that rollout was written to in the last 10 seconds,
  else idle, as in Code Reviewer. The session id is kept in the row once
  found, and the agent's page and the index read the rollout by it
  (`services/agents/codex.rs`, `codex_transcript.rs`, from Code
  Reviewer's `codex.rs`, `recent_writes.rs` and `codex_chat.rs`).

- **Step 7, Stop** (2026-12-20). Stop in the agent's status bar asks
  in a `ConfirmDialog`, then ends its terminal (tmux or Rex), which may
  be gone already, and soft-deletes the agent, an update event setting
  `deleted_at` (`agents::delete`, `DELETE /api/agents/:id`, bearer token
  alone, `agents_delete`). Its port is free again; its transcript stays.

- **Step 8, Continue** (2026-12-20). An agent whose terminal is gone,
  as after a restart, shows as stopped, and its status bar offers
  Continue: a new terminal in the worktree, with the agent's port and
  session name, typing `claude --resume <id>` or `codex resume <id>`
  (`core/src/app/agents_terminals.rs`, `POST /api/agents/:id/terminal`,
  bearer token alone, `agents_terminals_create`). The row keeps the new
  terminal's ids.

- **Step 9, a port per agent**, was built in step 1.
- **Step 10, presets** (2026-12-20). Above the prompt box, the presets
  Arc ships: the five of the mockup's seed (Explain this change, Review
  for bugs, Write tests, Summarize for the PR, Save a screenshot).
  Clicking one puts its prompt in the box, replacing what was there, to
  edit and send (`projects/agents/components/prompt_presets.js`).
- **Presets in Settings** (2026-12-24). Settings → Presets
  (`/settings/presets/edit`) edits each preset's name and prompt, and the
  sections it shows in: Agents, Code and Artifacts, all checked by
  default. They are kept in the community's settings, `prompt_presets`.
  Until the first save, the shipped five show, translated
  (`lib/arc/prompt_presets.js`). Agents shows them above the prompt box.
  Code shows them above a draft review's note, and one fills the note.
  Artifacts has no prompt box yet, so its presets show nowhere for now.

- **Step 11, start an agent from New project** (2026-12-20). New
  project has Start an agent: Not now, `claude` (chosen, as in the
  mockup) or `codex`. Create makes the project, then starts the agent in
  the server's first terminal (Rex when installed, else tmux), named as
  a blank name is, and opens its page.

### Deviations from the plan in step 11

- **The page makes the two calls**, the project's and then the agent's,
  rather than one call in core doing both: each is already a call of its
  own, and the page only chains them.
- **When the agent can't start**, the project is kept and New agent
  opens for it, to try again, without the error; the project's create
  has succeeded by then.
- **A select, not the mockup's segmented buttons**: the core components
  have no segmented control.

### Deviations from the plan in step 10

- **The presets are in the page**, translated like every word on it,
  and not in the database, since editing them in Settings comes later.
- **Their wording is the mockup's as written**: "against main", and
  "the artifacts directory" without its path. Filling in the project's
  base branch and artifacts directory is the templated presets, which
  come later (see Ideas).

### Deviations from the plan in step 8

- **Continue is a server action, not an event**, as prompts are: the
  server writes the new terminal's ids itself
  (`app_agents::update_terminal`).
- **It resumes the session the row keeps**, which follows Claude Code's
  `/clear` (step 6). A Codex whose session id was never found starts
  anew, as `codex`.
- **Continue is on the agent's page only**, not on the index.

### Deviations from the plan in step 6

- **Not checked against a real Codex**: Codex isn't installed on this
  machine. The readers are Code Reviewer's, with its tests.
- **Codex's local server is left out** (Code Reviewer's
  `codex_local.rs`), which a daemon-backed Codex uses instead of an open
  rollout. Such a Codex shows as running, with no messages, until it is
  added.
- **No cache of open files**: `lsof` runs on each status asked for a
  running Codex, rather than keeping what it found in memory, since
  core keeps no state between requests.
- **The kept session id is written without an event**, as a change the
  server finds rather than one a person makes
  (`app_agents::update_agent_session_id`). Claude Code's is kept too
  when a `/clear` changes it, so the transcript and Continue follow it.

### Deviations from the plan in step 5

- **A device asks the server through its HTTP client**
  (`create_on_device`, as `avatars::update_on_device` does), since a
  prompt, an image or Show in terminal is no row of a table. All three
  routes take the bearer token alone, as they act on the server's
  machine.
- **`base64` is now a dependency of core** in every build, not only
  with object storage, for the pasted images.
- **Show in terminal opens the window on the server's machine**, in
  the terminal app found there first (Ghostty, kitty, WezTerm, iTerm2,
  then Terminal), as in Code Reviewer. There is no setting to pick one.
- **Prompt images go in `<artifacts directory>/prompt-images/`**, the
  project's own directory, where Code Reviewer used a folder per
  repository and worktree, and wrote a `.gitignore`.
- **Code Reviewer's prompt layout toggles** (pin, taller box) are left
  out.

### Deviations from the plan in step 4

- **"Chat" is "messages" in the code too**: Code Reviewer's
  `ChatHistory`, `ChatMessage` and so on are `Transcript`, `Message`,
  `MessagePart`, as the Names section asks.
- **Markdown is rendered on the server** with `comrak`, a new
  dependency of core, as in Code Reviewer; raw HTML is left out. Its
  helper is `services/agents/markdown_html.rs`, beside its one user,
  since `helpers.rs` is a framework file.
- **Messages read oldest first**, so the prompt form can go below them
  in step 5. Code Reviewer shows them newest first, with the prompt
  above. Its message filters and font sizes are left out.
- **The last message on the index** is read from the transcript's last
  256 KB alone, since it is asked every 2 seconds.
- **The breadcrumbs name the agent** through `current_agent.svelte.js`,
  as they name the project.

### Deviations from the plan in step 3

- **The statuses** are busy, idle, running, no agent, stopped and
  unknown. There is no "waiting for you": Claude Code's status file
  says only `busy`, `idle` and `shell` (a command running, shown as
  busy). "Running" is an agent that reports no status, as a Codex
  whose rollout isn't open yet. "No agent" is a terminal whose agent exited.
- **The agent's process is found on its terminal**, not by the stored
  session id: after a `/clear`, Claude Code's session id changes. The
  status carries the current one, for the transcript in step 4.
- **The index showed no last message** until step 4.
- **The shell, tmux and Rex are found once per run** and kept, as in
  Code Reviewer, since the status is asked every 2 seconds. This
  replaces step 1's detection at each create.

### Deviations from the plan in step 2

- **Rex's window is labelled `PORT=<port>`**, as in Code Reviewer, and
  its session `<project>-<agent>` like tmux's, not numbered: Rex labels
  may repeat, since Arc finds the session by id.
- **The Rex CLI is also looked for** where the Rex server installs it,
  under `~/Library/Application Support/com.superlogical.rex/`, beside
  Code Reviewer's `/Applications/Rex.app` path and the PATH.
- **Rex's reads run one after another**, not at the same time: core's
  `futures-util` is optional, and adding it is a dependency change.
- **Tests** give `Rex` a script standing in for the CLI, which logs its
  calls, so no Rex session is made.

### Deviations from the plan in step 1

- **The port is built now**, not in step 9: it fit easily. It is the
  lowest from 4001 that no live agent's row holds, in any project.
  There is no Port field, unlike Code Reviewer's form.
- **Create opened the agents list** until the show page (step 4); it
  now opens the agent's page.
- **The tmux session's name** is `<project>-<agent>`, each lowercased
  with words joined by `-`, at most 64 characters, as the plan said for
  Rex's label. When tmux already runs one of that name, `-2`, `-3`… is
  added.
- **A blank name** is `<agent> <n>`, where `n` counts the project's
  agents of that program, deleted ones too, so a name never comes back.
- **Codex starts** (`codex` typed in), but its session id stays empty
  until step 6.
- **The agent's session id is a UUIDv7**, which Claude Code accepts;
  the core crate has no v4 feature.
- **The shell and tmux were detected at each create**; since step 3,
  once per run.
- **Tests** start agents on a tmux server of their own, with `echo` for
  the agent, so nothing real runs. The web server's route test covers
  the bearer token and a missing project, not a real create.

## Ideas (not planned)

- Templated presets could fill in the project's base branch and its
  artifacts directory's path, which the mockup's presets name loosely.
- Continue could be offered on the index too, beside a stopped agent.
- Codex's local server (Code Reviewer's `codex_local.rs`), for a
  daemon-backed Codex, if one is used.

- New agent could show the name a blank one gets (`claude 3`), asked of
  the server.

## Names

- **An agent** is one coding agent (`claude` or `codex`) running in a
  terminal in the project's worktree. The UI and the code both say
  "agent"; "chat", "prompt session" and "session" are not used.
- **Messages** are what the agent's transcript holds: prompts sent and
  the agent's answers. They are read from the transcript, never stored.
- Code: table `app_agents`, `core/src/data/app_agents/`,
  `core/src/app/agents.rs`, Tauri commands `agents_list`, `agents_get`,
  `agents_create`, `agents_delete`, `agents_messages_list`,
  `agents_prompts_create`; JavaScript `agentsList` and so on.

## Pages

| Path | Page | From Code Reviewer |
| --- | --- | --- |
| `/projects/:id/agents` | `projects/agents/ProjectsAgentsIndexPage.svelte` (built as a landing page) | `SessionsIndexPage` |
| `/projects/:id/agents/new` | `projects/agents/ProjectsAgentsNewPage.svelte` | `SessionsNewPage` |
| `/projects/:id/agents/:agent_id` | `projects/agents/ProjectsAgentsShowPage.svelte` | `SessionsShowPage` |

Breadcrumbs: `Projects › Push on finish › Agents › Review for bugs`, and
`… › Agents › New agent`. The gutter's Agents tile stays open on all
three.

- **Index.** The project's agents, newest first. Each row: name, agent
  (`claude` or `codex`), terminal (Rex or tmux), its live status (busy,
  waiting for you, idle, stopped) and the start of its last message. A
  New agent button. It refreshes while visible, as Code Reviewer's does
  every 2 seconds.
- **New.** Name (an optional field; left blank, `<agent> <n>`, such as
  `claude 1`), agent (`claude` or
  `codex`) and terminal (Rex when installed, else tmux). Create starts
  the terminal in the worktree, runs the agent, and opens its page.
  Presets come later (see Build order).
- **Show.** A status bar (status, terminal, Show in terminal, Stop), the
  messages read from the transcript, and a prompt form at the bottom
  that types the prompt into the agent's terminal. It refreshes while
  visible. Pasted images are saved in the artifacts directory, which Arc
  creates then (decided).
- **Project overview.** Its Agents panel lists the agents with their
  status, as the mockup shows, once the index works.

Code Reviewer's Commit, Rebase and Merge belong to the project in Arc,
on its overview, not to an agent.

## Data

`app_agents`, an online table like `app_projects`. The server is the
source of truth, and the terminals, worktrees and transcripts are on its
disk; the apps only ask it, as if it were another computer (see "Data"
in `arc-projects-and-review.md`):

| Column | Meaning |
| --- | --- |
| `id`, `project_id`, `user_id` | the agent, its project and who started it |
| `name` | as shown; the Rex session is labelled `<project>-<name>` |
| `agent` | `claude` or `codex` |
| `terminal` | `rex` or `tmux` |
| `terminal_session_id` | tmux's session name, or Rex's session id |
| `terminal_block_id` | Rex's block id; none for tmux |
| `agent_session_id` | the agent's own session id, to find its transcript |
| `port` | its own `PORT`, the lowest free from 4001, as in Code Reviewer |
| `inserted_at`, `updated_at`, `version`, `deleted_at` | as every online table |

Live state is looked up, never stored: the status, whether the terminal
runs, and the messages.

- **Claude Code** takes `--session-id <uuid>` at start, so Arc picks the
  id and stores it before the agent writes anything.
- **Codex** chooses its own; Arc finds it from the rollout file its
  process has open, as Code Reviewer's `codex.rs` does, and stores it
  once found. To be checked.

## Code to bring from Code Reviewer

| Code Reviewer | Arc | What it does |
| --- | --- | --- |
| `services/tmux.rs` | `services/tmux.rs` | sessions: create, kill, send a prompt to a pane |
| `services/rex.rs` | `services/rex.rs` | the same through the Rex CLI, by block id |
| `services/terminal_app.rs` | `services/terminal_app.rs` | Show in terminal |
| `services/process.rs` | `services/processes.rs` | which agent runs in a pane |
| `services/agents/` | `services/agents/` | each agent's status and transcript (`claude_code*.rs`, `codex*.rs`, `chat.rs`); Cursor's left out |
| `app/sessions/on_host.rs` | `app/agents.rs` | the parts that start and list a session, keyed by stored ids instead of the `arc-` prefix |
| `PromptForm`, `ChatMessage`, `SessionStatusBar`, `AgentBadge` | `projects/agents/components/` | the show page's pieces |

Left out: the `arc-*` naming, worktree discovery (the project has its
worktree), and notifications and the bell (later). Kept: a `PORT` per
agent, and Continue, if easy.

## Build order

Small steps, each working end to end:

1. **Table and New.** `app_agents`, `agents::create` starting a tmux
   session in the worktree running `claude --session-id <uuid>`; the
   index lists the stored agents, without status.
2. **Rex.** The terminal choice on New, by block id.
3. **Status.** The live status on the index and overview, from the
   agent's own files.
4. **Show page.** The messages from Claude Code's transcript; refresh
   while visible.
5. **Prompts.** The prompt form, typed into the terminal; Show in
   terminal.
6. **Codex.** Its transcript and status.
7. **Stop.** Kills the terminal and soft-deletes the agent, behind a
   `ConfirmDialog`.
8. **Continue**, if easy: an agent whose terminal is gone, after a
   restart, shows as stopped with Continue, which starts a new terminal
   running `claude --resume <agent_session_id>` (Codex likewise).
9. **Port**: a `PORT` of its own per agent, as in Code Reviewer. Lower
   priority, but kept.
10. **Presets** (decided): a few prompts Arc ships, which fill the
   textarea; editable in Settings later.
11. **Start an agent from New project** (an open item of projects).

## Questions

1. **A port per agent?** Answered: yes, each agent gets its own `PORT`,
   as in Code Reviewer. Lower priority (step 9).
2. **After a restart?** Answered: Continue, if it is easy (step 8).
3. **The agent's name?** Answered: an optional Name field on New; left
   blank, Arc names it `<agent> <n>`, such as `claude 1`. The list shows
   it, and the Rex session is labelled `<project>-<name>`.
4. **Refresh?** Answered: polling while the page is visible, to start.
