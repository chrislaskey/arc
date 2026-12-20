# Arc: projects, chats, code and artifacts (high-level thinking)

Status: the flows are chosen (see "Layout" under Decided); next is
building the initial UX clickthrough screens, projects first. "Decided"
holds what the user has agreed to; everything else is options and open
questions.

Code Reviewer (`~/code/code_reviewer`, the legacy Arc app) is a UI over
tmux and Rex sessions running coding agents. Arc is the rewrite. How it
does sessions and artifacts is summarized at the end.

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
  branch it starts from, and the artifacts directory. Starting a chat
  and archiving come back later (see "Open items" below).
- **The repository is picked from a list**, as in Code Reviewer: the
  person lists directories, each a repository or a folder of them looked
  into one level deep, and New project offers the repositories found. The
  default artifacts directory is configurable too. Both are kept in the
  database, as the community's settings (`projects_repository_directories`,
  `projects_artifacts_directory`), edited at `/settings/projects/edit`
  (built). The repositories are found where core runs, see
  `core/src/app/repositories.rs`.

### Data

- **Arc keeps data in its database**: what the person decides and the ids
  it needs to find things again.
- **Live state is looked up, never stored**: agent busy/idle/waiting, git
  status, whether a terminal is running.

### Sections of a project

- **Chats**, **Code** (formerly Review) and **Artifacts**.
- **Chats** has pages of its own (index, show, new), with a UI like Code
  Reviewer's Sessions. Other pages open the same chats in a sidebar, from
  a button or other actions: the list of the project's chats, one chat,
  or a new one.
- **The sidebar doesn't follow you** from page to page. Each page opens it
  when needed.
- **Code** shows the code on the left and can open the chats sidebar on
  the right. To start, Code shows only the diff: no grouping, no tracing,
  no inputs/outputs analysis.
- **Artifacts** shows the project's files. A chats sidebar there comes
  later.
- **On the phone**, the chats sidebar is a panel that slides up over the
  bottom of the screen, expands to full height and goes back.
- **Not settled:** how chats appear inside Code and Artifacts. The
  docked sidebar in the mockups is a placeholder; explore more ideas
  before building it.

### Layout (mockups 8 and 9)

The template's shell, with the gutter holding the project's sections.

**Desktop (mockup 8, `#gutterHome`):**

- **Gutter**, top to bottom: **Home** (to `/home`), a divider line, then the
  project's tiles, and **Settings** at the foot.
- **In a project**, the tiles are **Project** (the project's home, an
  overview), **Chats**, **Code** and **Artifacts**. The open one is
  joined to the page like a folder tab. No badges on the tiles.
- **On Home** (no project open), below the divider, a single
  **+ Project** tile that opens the New project page.
- **Header**: "Arc" as plain text, then breadcrumbs naming every level:
  `Projects › Push on finish › Code › …`. Each crumb is a link. The
  project's name goes to its Project page; a switch icon beside it
  opens a menu to switch projects (keeping the section), with All
  projects and New project.
- **Project page** (overview): name, repo, branch → base, status,
  worktree, the project's actions (Merge, Close), and panels for Chats,
  Code (changed files) and Artifacts (thumbnails).
- **Section pages** (Chats, Code, Artifacts) are titled by the section,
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
  named once: in the ‹ link on a section page, or under the title on a
  chat or artifact page. No project switcher in the header.
- **Chats** on Code and Artifacts slide up in a sheet (half, then full
  height), as above.
- The bar differs from the template's, so building it may need a
  `[[divergence]]` in `framework.toml`, or an option in the template's
  bar.

### Chats

- **Names.** In code, an agent run is a `prompt_session` and each input
  sent to it a `prompt_message`. The UI says "Chats" for now, as the more
  familiar word.
- **A project has many prompt sessions.** Each stores the ids to find its
  terminal and its agent's own session again.
- **Prompt messages are read** from the agent's transcript, not stored.
- **Every chat runs in a terminal**, Rex or tmux. Both are supported, as
  in Code Reviewer, whose code can be reused.
- **Agents: `claude` and `codex`.** Not Cursor's `agent` or `pi` yet.
- **One Rex session per chat** (tmux likewise). See "Terminals for
  chats" below.
- **No `arc-*` prefix.** Arc finds its sessions by the ids it stores, not
  by name. A Rex session is labelled `<project>-<chat>` so a person can
  read it in the terminal app.
- **Several chats may work in one worktree.** Two agents editing the
  same files is an acceptable risk; nothing stops it.
- **Templated presets come later.** A preset could hold placeholders Arc
  fills from the page, e.g. "Explain `{selection}` in `{file}`" from
  Code. Nice to have, not now.
- **Presets.** A chat offers preset prompts. Clicking one fills the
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
2. Chats
3. Code
4. Artifacts

## Open items

Things taken out to start minimal, to come back to:

- **Start a chat from New project.** The form had a "Start a chat"
  choice (Not now, `claude`, `codex`). Add it back once chats are built.
- **Archive.** Add it back once projects have statuses (see question 3).

## Open questions

### Projects

1. **Where does the server run?** In Code Reviewer the desktop app is the
   server and the phone signs into it. If Arc does the same, the database
   lives on the desktop and nothing needs offline sync. Or a hosted
   server the desktop syncs to?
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

## Terminals for chats

Code Reviewer runs one agent per tmux or Rex session, named `arc-<name>`.
Its tmux code shows one agent status per tmux session (several agents in
one session is listed as unsupported). Its Rex code already works per
terminal block, by block id.

**One tmux/Rex session per chat** (decided):

- Reuses Code Reviewer's code as it is: one agent per session.
- A chat starts, stops and is cleaned up on its own: closing a chat kills
  its session; closing a project kills every one of its chats' sessions.
- Arc stores the session's name (tmux) or ids (Rex) in the prompt
  session. The label `<project>-<chat>` (decided) keeps a project's chats
  together in the terminal app.

**One session per project, a window or pane per chat:**

- The terminal app shows a project's chats together.
- Needs per-pane tracking for tmux (window and pane ids), and stopping one
  chat means closing one pane without disturbing the others.

A separate tmux *server* per chat (`tmux -L`) isn't needed: sessions on
the person's own tmux server keep chats apart already.

**Finding each chat's transcript.** Several chats in one worktree share a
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
