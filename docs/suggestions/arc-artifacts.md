# Arc: Artifacts

Status: built 2026-12-25 while the user was away, in the steps below.
The user asked for this work and said to use my judgement. Every choice
I made without them is listed under "Decided while the user was away",
so they can review it.

Artifacts are the files agents make for the person to look at, such as
plans, notes, screenshots and HTML pages. They go in the project's
artifacts directory, on the server's disk. See "Artifacts" under
Decided in `arc-projects-and-review.md`.

## What the user asked for

1. Prompts tell the agents where to put artifacts.
2. Files put there can be seen from inside the app.
3. The Agents prompt can take any file, not only images.
4. The project's Artifacts page lists the files in the artifacts
   directory. Each file can be viewed (images) or used (HTML pages).
5. Pick between viewing inside the app and opening the browser, as
   Code Reviewer does.

## Steps

1. **Agents are told the directory.** Each agent's terminal gets
   `ARC_ARTIFACTS_DIRECTORY`, set to the project's artifacts directory.
   The agent's own instructions name the directory too:
   - Claude Code: `--append-system-prompt '<text>'`, on start and on
     Continue (`--resume`), since a resumed session doesn't keep it.
   - Codex: `-c developer_instructions="<text>"`, before `resume`.
   The text is in `agents::artifacts_instructions`.
2. **The list and one file** (`core/src/app/artifacts.rs`). `list` gives
   every file under the directory, newest first, with each file's kind
   (image, HTML, Markdown, text, PDF, video, audio, other). A missing
   directory is an empty list. `get` gives one file. For Markdown it
   also gives the file as HTML (comrak, raw HTML left out), and for
   text, the file's text. A device asks the server for both.
3. **Links to the files** (`core/src/app/artifacts_links.rs`). The server
   serves a file at `/api/artifacts_links/<token>/<path>`. The token is
   random, opens one project's artifacts directory, and lasts 12 hours.
   The server keeps the tokens in memory (`ServerState`). Asking for a
   link again returns the same token while at least an hour of it is
   left. The token is needed because an `<img>`, an `<iframe>` and the
   system browser can't send the bearer token. Each file is sent with
   Code Reviewer's sandbox Content-Security-Policy, so an HTML
   artifact's scripts run on an opaque origin of their own. They can't
   act as the signed-in pages, even on the web, where the files share
   the app's origin.
4. **The Artifacts page** (`/projects/:id/artifacts`). Every file is
   listed newest first, as a grid of tiles. An image shows its picture;
   other kinds show an icon, with the folder, the size and how long ago
   the file changed. The list is fetched again every 5 seconds while the
   page is visible, so a file an agent writes shows up on its own.
5. **An artifact's page** (`/projects/:id/artifacts/<path>`). It shows
   the file by its kind:
   - image: the picture
   - HTML and PDF: in a sandboxed `<iframe>`
   - Markdown: the HTML from core
   - text: the text, with syntax colours
   - video and audio: the player
   - other: a Download link
   Every kind has **Open in browser**, and HTML has **Reload**.
6. **Any file in an agent's prompt.** The Add image button is now
   **Attach**, and paste and drop take any file too. Images are still
   saved in `prompt-images/`. Other files go in `prompt-files/`, under
   their own name (`notes.pdf`, then `notes-2.pdf`). The prompt names
   each file's path. The module is now `agents_prompt_files`, and so are
   its route and command. The route takes bodies up to 50 MB; the 2 MB
   default had refused larger images.
7. **The overview's Artifacts panel** lists the newest files, with a
   link to the Artifacts page.

## Decided while the user was away

- **View inside the app, with Open in browser beside it.** Images,
  Markdown, text, PDFs and HTML show on the artifact's page in the app.
  That's the point of the section, and on a phone, leaving the app is
  awkward. An HTML page runs in a sandboxed `<iframe>`
  (`allow-scripts allow-popups allow-downloads allow-forms`), served
  from the server with the sandbox CSP. It never runs in a Tauri
  webview of its own: that window would share the app's IPC bridge.
  **Open in browser** opens the same link in the system browser, for a
  page that wants the whole window, or one the iframe can't show.
- **To check in the app:** the desktop build (not `bin/dev`) loads its
  pages from `tauri://localhost`. Loading an `http://` server into it may
  count as mixed content. If artifacts don't show there, Open in
  browser still works. The fix would be to serve the server over HTTPS,
  or to have the app fetch the bytes through a command. Under `bin/dev`,
  the pages come from the Vite server, which passes `/api` to the web
  server, so the links work.
- **The links are under `/api/`**, so Vite's `/api` proxy already
  carries them in development and `vite.config.js` (a framework file)
  needs no change.
- **A link is a capability.** Anyone with the URL can read that one
  project's artifacts for up to 12 hours. Code Reviewer served every
  artifact to anyone who reached the server. A path that leaves the
  directory (`..`, an absolute path, or a symlink out of it) is refused,
  and so is a hidden file or folder. Tokens are lost when the server
  restarts; the page then asks for a new one when it loads.
- **Hidden files and folders are left out** of the list, and links to
  them are refused. Symlinks are not followed. The list stops at 5,000
  files.
- **Markdown is rendered in Rust**, with the same comrak settings as
  agents' messages, as AGENTS.md prefers Rust to JS. Text is capped at
  1 MB; a larger file shows a note and Open in browser.
- **Pasted images keep `prompt-images/`**, so the paths of earlier
  prompts still work. Other files go in `prompt-files/`.
- **Codex in a container** gets no `-c developer_instructions` and no
  `ARC_ARTIFACTS_DIRECTORY`, because its command is built by
  `services/agents/container.rs`, and the artifacts directory may not be
  mounted in the container. Not checked against a real Codex either,
  since none is installed here.
- **On the web, artifacts show as a list only.** Asking for a link takes
  the bearer token, which the browser's pages don't send, so on the web
  there are no pictures and no frames. This fits "The web is for
  signing in at most" in `arc-projects-and-review.md`.
- **An HTML artifact can't reach the app's commands.** Under `bin/dev`
  the frame's address shares the app's origin, but the CSP sandbox
  gives the frame an opaque origin of its own. Tauri 2 also asks each
  command for a key that only the app's own page holds.
- **Commits:** one per step, local, none pushed, as in the earlier
  sessions.
- **The route for the files has no user.** It uses the token alone.
  Listing (`GET /api/projects/:id/artifacts`) and getting a file take
  `CurrentUser`, as `code_changes` does. Asking for a link
  (`POST /api/projects/:id/artifacts_links`) takes the bearer token
  alone, since it opens files on the server to whoever holds the link.

## Not built (suggestions)

- Dropping or pasting files into the Artifacts page itself (open
  question 6 in `arc-projects-and-review.md`).
- Deleting or renaming an artifact from Arc.
- Folders as their own level on the Artifacts page, a filter by name,
  and sorting by name.
- Thumbnails of HTML pages and PDFs.
- An agents sidebar on Artifacts (decided as "later").
- Deleting a project's artifacts on Merge or Close, as Code Reviewer
  does. Arc keeps them for now, since the directory is outside the
  worktree and closed projects stay as history.
- Live updates pushed from the server (a file watcher) instead of
  polling every 5 seconds.
- Images in a Markdown artifact with a relative path (`![](shot.png)`)
  don't show yet: the app would have to point them at the link.
