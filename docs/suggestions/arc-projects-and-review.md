# Arc: projects, agents, code and artifacts (high-level thinking)

Status: the flows are chosen (see "Layout" under Decided). Projects are
built (see "Built" below), and so are agents, in the steps of
`arc-agents.md`.
"Decided" holds what the user has agreed to; everything else is options
and open questions. "Chats" were renamed **Agents** (2026-12-20), in the
UI and the code; the mockups still say Chats.

Code Reviewer (`~/code/code_reviewer`, the legacy Arc app) is a UI over
tmux and Rex sessions running coding agents. Arc is the rewrite. How it
does sessions and artifacts is summarized at the end.

## Built

- **Projects** (2026-12-20): `app_projects`, an online table
  (`core/src/app/projects.rs`): the server holds it, and a device asks
  it for every read and write. Create (`/projects/new`) makes the
  worktree `<repository>/.worktrees/<branch>` on the server's machine,
  on a new branch from the base branch, or on the branch when it is
  there already, then writes the row. `.worktrees` goes in the
  repository's `.git/info/exclude`, never `.gitignore`. The repository
  must be one the community's settings list. A blank branch is made
  from the name, and a blank artifacts directory is the repository's
  default with a folder per branch. `POST /api/projects` takes the
  bearer token alone, since it runs git on the server.
- **A project's pages**: its overview at `/projects/:id`, and landing
  pages for Agents, Code and Artifacts. The gutter shows the project's
  tiles inside a project, and the breadcrumbs name it. Merge, Close and
  the panels' content come later.
- **Agents** (2026-12-20): `app_agents`, an online table. New agent
  starts a tmux or Rex session in the worktree running
  `claude --session-id <id>` or `codex`, with a `PORT` of its own. The
  Agents page and the overview show each agent's live status; an
  agent's page shows its messages from its transcript, sends prompts
  (with pasted images), Show in terminal, Stop and Continue, and offers
  presets. New project can start an agent. See "Built" in
  `arc-agents.md`.
- **Code** (2026-12-20): `/projects/:id/code` shows what the worktree
  changed against its base branch (commits, uncommitted changes and
  untracked files), file by file, with syntax colours; a change in a
  Rust or Elixir function shows the whole function. A files panel on
  the left can be hidden. See `arc-code.md`.
- **Artifacts** (2026-12-25): `/projects/:id/artifacts` lists the files
  in the artifacts directory as tiles, newest first, and refreshes every
  5 seconds. An artifact's page shows the file in the app, with Open in
  browser beside it. Images, PDFs and HTML pages (in a sandboxed frame)
  come from a 12-hour link; Markdown and text come from core. Agents are
  told the directory, and a prompt can take any file. See
  `arc-artifacts.md`.
- **Repositories from the server**: New project's repositories, and the
  directories in Settings with their counts, are found on the server's
  disk; a device asks `GET /api/repositories`.
- **Actions menu on a project's page** (2026-12-28): the Code page's Git
  menu, named Actions, beside the description, read from
  `GET /api/projects/:id/git_status` rather than the whole diff. When
  the worktree's folder is gone, as when it was removed outside Arc, the
  menu says so and offers Close in Arc only alone. That is the same
  close: the server sees the folder is gone, runs `git worktree prune`
  in place of `git worktree remove`, stops the agents and marks the
  project closed. Nothing else on disk changes.

## Decided

### Projects

- **A project is one feature**: a repository, a worktree and a git branch.
- **A project has a status**, so closed ones stay as history. Some
  actions clean up (remove the worktree, delete the branch, ...) and set
  the status.
- **The project goes in the URL** (`/projects/:id/...`). "Current project"
  only remembers the last one picked, for Home and the nav. Two windows
  can show two projects, and a link always opens the same project.
- **A project is not a community.** Start with the template's
  single-community setting: each person has one default community, the
  pages show no choice, and projects go in it.
- **Server settings as in Code Reviewer**: accounts made on the server
  by hand (`cargo run -p app_web -- accounts users create <email>`),
  password sign-in alone (no emailed codes), nothing sold, no support or
  forum, one community each (`.env.example`'s `SERVER_SETTINGS`). The
  gutter and the phone's menu have no Communities, Support or Forum.
- **New project starts minimal**: repository, name, branch and the
  branch it starts from, and the artifacts directory. Starting an agent
  and archiving come back later (see "Open items" below).
- **Projects are an online table** (2026-12-20): the server holds them,
  as in Code Reviewer, where the desktop runs the server. The worktree
  goes in `<repository>/.worktrees/<branch>`.
- **The repository is picked from a list**, as in Code Reviewer: the
  person lists directories, each a repository or a folder of them looked
  into one level deep, and New project offers the repositories found. The
  default artifacts directory is configurable too. Both are kept in the
  database, as the community's settings (`projects_repository_directories`,
  `projects_artifacts_directory`), edited at `/settings/projects/edit`
  (built). The repositories are found where core runs, see
  `core/src/app/repositories.rs`.

### Data

- **The web server is the source of truth** (2026-12-20). Arc has no
  offline mode: everything happens where the web server runs, and the
  desktop and phone apps reflect its current state. This differs from
  the template's offline-first design, where a device validates and
  writes locally, then syncs. A device's SQLite database is a cache:
  reading and writing it is fine, but the server's datastore is the
  record. So Arc's tables are online tables, as `app_projects` is.
- **Code and artifacts are on the server's disk.** Every read and write
  of a repository, worktree, terminal or artifact happens on the
  server's machine, never the device's. Assume the server is another
  computer, even when it is the same one: the desktop app may connect to
  a server elsewhere, so the desktop and the phone work alike.
- **The desktop app can start the server**, as Code Reviewer's does
  (decided 2026-12-20, not built). It is then one of the computers the
  server may run on; the apps still talk to it as to any other.
- **Arc keeps data in its database**: what the person decides and the ids
  it needs to find things again.
- **Live state is looked up, never stored**: agent busy/idle/waiting, git
  status, whether a terminal is running.

### Sections of a project

- **Agents** (formerly Chats), **Code** (formerly Review) and
  **Artifacts**.
- **Agents** has pages of its own (index, show, new), with a UI like Code
  Reviewer's Sessions, see `arc-agents.md`. Other pages open the same
  agents in a sidebar, from a button or other actions: the list of the
  project's agents, one agent, or a new one.
- **The sidebar doesn't follow you** from page to page. Each page opens it
  when needed.
- **Code** shows the code on the left and can open the agents sidebar on
  the right. To start, Code shows only the diff: no grouping, no tracing,
  no inputs/outputs analysis.
- **Artifacts** shows the project's files. An agents sidebar there comes
  later.
- **On the phone**, the agents sidebar is a panel that slides up over the
  bottom of the screen, expands to full height and goes back.
- **Not settled:** how agents appear inside Code and Artifacts. The
  docked sidebar in the mockups is a placeholder; explore more ideas
  before building it.

### Layout (mockups 8 and 9)

The template's shell, with the gutter holding the project's sections.

**Desktop (mockup 8, `#gutterHome`):**

- **Gutter**, top to bottom: **Home** (to `/home`), **+ New** (the New
  project page), then the project's tiles, and **Settings** at the foot.
  Home and New are always there, so the tiles stay put.
- **In a project**, the tiles are **Project** (the project's home, an
  overview), **Agents**, **Code** and **Artifacts**. The open one is
  joined to the page like a folder tab. No badges on the tiles. Outside
  a project, such as on Settings, they are the tiles of the project last
  opened in the window, once one was. Agents, Code and Artifacts open
  the page last opened in them, such as an agent's or a review's, and a
  double click opens the section's own page.
- **Header**: "Arc" as plain text, then breadcrumbs naming every level:
  `Projects › Push on finish › Code › …`. Each crumb is a link. The
  project's name goes to its Project page; a switch icon beside it
  opens a menu to switch projects (keeping the section), with All
  projects and New project.
- **Project page** (overview): name, repo, branch → base, status,
  worktree, the project's actions (Merge, Close), and panels for Agents,
  Code (changed files) and Artifacts (thumbnails).
- **Section pages** (Agents, Code, Artifacts) are titled by the section,
  with the branch under it; the project's actions stay on Project.
- **Pages, not modals.** A form such as New project is a page of its
  own, with its own URL (`Projects › New project`). Code Reviewer has no
  modals; this is the default, not a hard rule.

**Phone (mockup 9, `#phoneGutter`, "Projects in bar"):**

- **Bottom bar**: **Projects**, Back, Forward, Menu. It is the template's
  bar with Projects in Home's place, since Home is just the list of
  projects. Projects slides up the quick switcher (open projects, All
  projects, New project).
- **Menu** slides up the gutter: Home, the divider, the project's
  sections, Settings and the theme.
- **Header**: "‹ up a level", then the page's title. The project is
  named once: in the ‹ link on a section page, or under the title on an
  agent or artifact page. No project switcher in the header.
- **Agents** on Code and Artifacts slide up in a sheet (half, then full
  height), as above.
- The bar differs from the template's, so building it may need a
  `[[divergence]]` in `framework.toml`, or an option in the template's
  bar.

### Agents

- **Names.** An agent run is an **agent**, in the UI and in the code
  (`app_agents`), see `arc-agents.md`. Its messages are read from its
  transcript. "Chat", "prompt session" and "prompt message" are not used.
- **A project has many agents.** Each stores the ids to find its
  terminal and its agent's own session again.
- **Messages are read** from the agent's transcript, not stored.
- **Every agent runs in a terminal**, Rex or tmux. Both are supported, as
  in Code Reviewer, whose code can be reused.
- **Agents: `claude` and `codex`.** Not Cursor's `agent` or `pi` yet.
- **One Rex session per agent** (tmux likewise). See "Terminals for
  agents" below.
- **No `arc-*` prefix.** Arc finds its sessions by the ids it stores, not
  by name. A Rex session is labelled `<project>-<agent>` so a person can
  read it in the terminal app.
- **Several agents may work in one worktree.** Two agents editing the
  same files is an acceptable risk; nothing stops it.
- **Templated presets come later.** A preset could hold placeholders Arc
  fills from the page, e.g. "Explain `{selection}` in `{file}`" from
  Code. Nice to have, not now.
- **Presets.** An agent's page offers preset prompts. Clicking one fills the
  textarea, ready to edit and send. Arc ships a few simple ones that the
  person can edit, replace and add to. This also answers "how do you ask
  about code": whatever way a preset says.

### Artifacts

- **Think Claude Artifacts, but local**: markdown, images, and HTML/JS
  pages that run in a browser. Everything made along the way goes there:
  a plan before the first prompt, a session's output, screenshots.
- **One directory per project.**
- **Arc never edits `.gitignore`** (Code Reviewer wrote one of `*` in
  its artifacts folder). The person picks where artifacts go, in
  Settings and on New project. If that is inside a repository, keeping
  it out of git is theirs to do.
- **Arc doesn't create the artifacts folder up front.** It stores the
  path, and a prompt that needs it names it, so the agent creates the
  folder when it first writes there. When Arc saves a file there
  itself, such as a pasted image, it creates the folder then.

### Platforms

- **The desktop and phone apps.** The web is for signing in at most.

### Build order

1. Projects
2. Agents
3. Code
4. Artifacts

## Open items

Things taken out to start minimal, to come back to:

- **Start an agent from New project.** Built (2026-12-20): "Start an
  agent", Not now, `claude` or `codex`.
- **Archive.** Add it back once projects have statuses (see question 3).

## Open questions

### Projects

1. **Where does the server run?** Settled (2026-12-20): anywhere,
   including started by the desktop app, as in Code Reviewer. It is the
   source of truth and does all the disk work, and the apps may be on
   other computers (see "Data" under Decided).
2. **Is a repository its own record?** Main branch, dev command, port and
   default artifacts directory belong to the repo, not each feature.
   Lean: yes, kept small.
3. **The statuses and the actions** that move between them (merge, close,
   reopen?), and what each cleans up.

### Code

4. **What Code shows by default:** the branch against `main`, uncommitted
   changes, or a single commit.

### Artifacts

5. **Where the directory is.** Chosen when the project is made, with a
   suggested default from Settings. It may be inside a git repository;
   Arc doesn't make git ignore it (decided). If closed projects keep
   their artifacts, the directory can't be inside the worktree.
6. **How things get in**: dropped or pasted into Arc, written by an agent,
   or saved by Arc itself (pasted prompt images, as Code Reviewer does).
7. **Copying for the phone.** Lean: none to start. The phone reads from
   the desktop's server, as in Code Reviewer, so HTML/JS artifacts work
   with the files beside them. Copying the whole folder is only needed to
   see artifacts while the desktop is unreachable.

## Terminals for agents

Code Reviewer runs one agent per tmux or Rex session, named `arc-<name>`.
Its tmux code shows one agent status per tmux session (several agents in
one session is listed as unsupported). Its Rex code already works per
terminal block, by block id.

**One tmux/Rex session per agent** (decided):

- Reuses Code Reviewer's code as it is: one agent per session.
- An agent starts, stops and is cleaned up on its own: stopping an agent
  kills its session; closing a project kills every one of its agents'
  sessions.
- Arc stores the session's name (tmux) or ids (Rex) in the agent's row.
  The label `<project>-<agent>` (decided) keeps a project's agents
  together in the terminal app.

**One session per project, a window or pane per agent:**

- The terminal app shows a project's agents together.
- Needs per-pane tracking for tmux (window and pane ids), and stopping one
  agent means closing one pane without disturbing the others.

A separate tmux *server* per agent (`tmux -L`) isn't needed: sessions on
the person's own tmux server keep agents apart already.

**Finding each agent's transcript.** Several agents in one worktree share a
directory, so Code Reviewer's lookup by directory (the agent's last chat
there) becomes ambiguous. Storing the agent's session id fixes that.
Claude Code takes one at start (`--session-id <uuid>`), so Arc can choose
it. For Codex, it would be found from the rollout file its process has
open; to be checked.

## UX mockups

Interactive HTML mockups of the flows are in
`docs/mockups/arc-flows/index.html`: open the file in a browser
(`open docs/mockups/arc-flows/index.html`). It needs no server; without
a network it falls back to system fonts. The chosen direction is 8 on
the desktop and 9 on the phone (see "Layout" under Decided). Each
variation has its idea, what to try, and its good points and costs:

1. **Folder tabs**: Home lists projects; a project page has tabs for
   Chats, Code and Artifacts; a Chats button docks the sidebar.
2. **Project rail**: open projects as tiles on a left rail, with
   needs-you dots; chats listed by name in the project's column; a
   resizable sidebar.
3. **Needs-you board**: Home in columns by state (Needs you, Working,
   Idle, Closed); answer a chat in a drawer from Home; a project page is
   an overview of its three sections.
4. **Ask from code**: select lines in the diff, then ask a chat you
   pick; the sidebar holds several chats as tabs; list-and-detail pages.
5. **Phone**: a section switch under the header, the template's bottom
   bar, and a chats sheet that slides up to half or full height.
6. **Split panes**: one or two panes, each showing Chats, Code or
   Artifacts; ⌘K jumps to a project, chat or action.
7. **Gutter sections**: Folder tabs with the tabs moved into the
   template's left gutter: Overview, Chats, Code and Artifacts, with
   Settings at its foot. Overview is the project's home, like Needs-you
   board's project page, and holds Merge and Close. "Arc" in the header
   goes to Home. Breadcrumbs name every level (Projects › Push on finish
   › Code › …). The project's crumb goes to the project's home, and a
   switch icon beside it opens a menu to switch projects.
   The gutter's tiles are dimmed on Home (the user likes this), and carry
   no needs-you badge.
8. **Gutter with Home**: 7 with a Home tile at the top of the gutter
   (to `/`), "Arc" as plain text, and the first project tile named
   Project again. A mockup switch on Home tries the project tiles there
   dimmed, hidden, or for the last project opened. The user chose
   dimmed, and likes the divider below Home. A fourth try, now the
   mockup's default: below the divider, only a "+ Project" tile that
   opens the New project page.

9. **Phone · Gutter**: variation 8 on a phone, with two mockup
   switches. Navigation: the template's bottom bar (Home, Back, Forward,
   Menu, with the gutter in Menu's sheet, as in Code Reviewer), a section
   bar (the gutter turned sideways), the template bar plus section tabs,
   the template bar with a Projects quick switcher in Home's place
   (Projects, Back, Forward, Menu; the user's idea, since Home is just
   the list of projects), or a left drawer. Header: "‹ up a level +
   title", or the breadcrumb trail scrolling sideways. Chats slide up in
   a sheet on Code and Artifacts. Chosen: Projects in bar with
   Back + title.

## Viewing a worktree's running app (options, not a requirement)

The case: the project is a web app that runs on a fixed port, say 3700,
from the main checkout, and a worktree's changes need to be seen running.

- **A port per worktree.** The usual answer, when the app reads its port
  from the environment. Ruled out in this case.
- **Take turns on the port.** Stop main's server and start the
  worktree's on 3700, then switch back. One at a time. Arc could do the
  switch, if the project records its dev command.
- **Bring the change to main.** Check out the worktree's commit in main
  (detached, since git won't check out a branch that another worktree
  has) and let main's server reload. Main must be clean.
- **Same port, separate addresses.** Each worktree binds 127.0.0.2:3700,
  127.0.0.3:3700 and so on (macOS needs a loopback alias per address),
  or runs in a container with its own network. Works when only the port
  is fixed, not the address. Shared things like the database still
  collide.
- **See it through artifacts.** The agent runs the app briefly and saves
  screenshots or a recording as artifacts. Good for a look, not for
  clicking around.

## How Code Reviewer runs sessions

From `core/src/app/sessions/` and `core/src/services/` there.

- **A session is a worktree plus a terminal, tied by name.** Creating
  `x` makes the worktree `<repo>/.worktrees/arc-x` on the branch `arc-x`,
  and a tmux or Rex session `arc-x` in it that runs a command (`claude`,
  `codex`, ...) with its own `PORT`, the lowest free from 4001.
- **Nothing is stored.** The list is the tmux and Rex sessions named
  `arc-*`, plus the `arc-*` worktrees found in the watched directories.
  After a restart, Continue starts a terminal in the worktree again and
  resumes the agent's last chat there, found in the agent's own files for
  that directory (`~/.claude/projects/...`, Codex's rollouts by `cwd`).
- **Status and chat come from the agent's files.** Claude Code reports
  its own status; Codex's is guessed from recent writes. The session page
  shows the chat from the transcript and types prompts into the pane.
  Images pasted into a prompt are saved as artifacts.
- **Lifecycle:** create, continue, commit, rebase, merge into `main`, and
  close (removes the worktree, keeps the branch).
- **Notifications:** a bell per session and device; a push when the agent
  goes from busy to idle.
- **Phone:** the desktop app runs the server (the `host` feature); the
  phone signs into it and asks it for everything (`sessions/online.rs`).

So Code Reviewer's "session" is close to Arc's project: one feature, one
worktree, one branch.

## How Code Reviewer does artifacts

From `artifacts/README.md` and `core/src/app/sessions/artifacts.rs` there.

- Files live in the main checkout, `artifacts/<project>/<worktree>/`,
  outside any worktree, so every worktree's show in one place. A
  `.gitignore` of `*` keeps them out of git.
- The desktop's own web server serves them at `/artifacts/...`, with an
  index page listing files newest first. Each is sent with a sandbox
  Content-Security-Policy, so an HTML artifact's scripts can't act as the
  signed-in pages.
- The phone signs into the desktop's server (custom server, over the
  tailnet) and reads them live. Nothing is copied.
- Images pasted into a prompt are saved as artifacts, in `prompt-images/`.
- A worktree's artifacts are deleted with it on Merge and Close.
