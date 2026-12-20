# Arc: agents (plan)

Status: a plan, not built. Questions 1, 2 and 4 are answered
(2026-12-20). The next area after projects. It covers the
Agents pages of a project (index, show, new), modeled on Code Reviewer's
sessions pages, which are the same idea. The decisions it builds on are
in `arc-projects-and-review.md` ("Agents" and "Terminals for agents").
Items marked **Question** need the user's answer before they are built.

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
- **New.** Name (optional, defaults to `<agent> <n>`), agent (`claude` or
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
3. **The agent's name.** Each agent needs a label: the list shows it, and
   the Rex session is labelled `<project>-<name>`. Either the New agent
   form has a Name field, which may be left blank, or Arc always names it
   itself, such as `claude 1`, `claude 2`. Lean: an optional field, with
   `claude 1` when it is left blank.
4. **Refresh?** Answered: polling while the page is visible, to start.
