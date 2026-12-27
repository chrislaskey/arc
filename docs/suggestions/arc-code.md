# Arc: Code (plan)

Status: planned 2026-12-20, being built. It covers the Code page of a
project, `/projects/:id/code`: the branch's changes, file by file. The
decisions it builds on are in `arc-projects-and-review.md` ("Code shows
only the diff: no grouping, no tracing, no inputs/outputs analysis").

## What the page shows

- **The changes of the project's worktree against its base branch**:
  everything since the branch left `base_branch` (the merge base, as a
  pull request shows it), including commits, staged and unstaged
  changes, and untracked files. Read on the server's disk, never
  stored. A device asks the server.
- **A files panel** (on the left at first; on the right since 2026-12-27): a rounded section on the dotted
  background, listing the changed files with their status and line
  counts. A click scrolls to the file. A button closes it; when closed
  it is not shown at all, and a button opens it again.
- **The code on the right**, one rounded section per file on the same
  dotted background, as Code Reviewer's ledger shows a file: a header
  with the path and its counts, which opens and closes the file, then
  its lines with two line number gutters, `+`/`−` signs and syntax
  colours (highlight.js, Code Reviewer's `syntax_highlight.js` and
  `CodeLines`).
- **The whole function**: in a Rust or Elixir file, a change inside a
  function shows the whole function, from its doc comments and
  attributes (`///`, `#[...]`, `@doc`, `@spec`, `@impl`) to its end,
  with the changed lines marked. Elixir clauses of one function that
  sit together count as one function. Found with tree-sitter, as in
  Code Reviewer. Changes outside any function, and every other
  language, show the changed lines with 3 lines around them.
- A file shows at most 2000 lines (a lock file should not freeze the
  page); the rest are counted. A binary file says so.

Not in this step: grouping, inputs/outputs, the nodes view, choosing
another base, an agents sidebar, comments.

## Steps

1. **Plan** (this doc).
2. **Core: the changed files and their lines.**
   `services/git_diffs.rs`: the merge base, the changed paths against
   the working tree (with untracked files) and a file's text at a
   commit, with the person's own `git`, as `git_worktrees.rs` does.
   `app/code_changes.rs`: `code_changes::list(deployment, user,
   project_id)` reads the project, then each file's lines: a diff with
   3 lines of context (the `similar` crate). Tests on a real repository
   in a temp folder.
3. **Core: the whole function.** `helpers/function_ranges.rs`: the line
   ranges of the functions of a Rust or Elixir text (tree-sitter).
   `code_changes` widens each change inside a function to the whole
   function, on each side of the diff.
4. **API and command.** `GET /api/projects/:id/code_changes` and the
   Tauri command `code_changes_list`, asking the server from a device;
   `codeChangesList` in both `svelte/src/lib/core/` files.
5. **The page.** The dotted background and syntax colours (Code
   Reviewer's `code_page.css`), `CodeLines` and `syntax_highlight.js`
   brought over, the files panel and the files.

## Built

All five steps (2026-12-20), not yet checked in the app.

- **Core.** `services/git_diffs.rs` and `app/code_changes.rs` as
  planned. A file that can't be read (a submodule, say) shows as binary
  rather than failing the page. A diff that takes over 2 seconds
  settles for a rougher one (`similar`'s timeout).
- **Whole functions.** `app/code_changes/function_ranges.rs` rather
  than `helpers/`, which is a framework file. A Rust `fn` anywhere
  (modules, `impl`s, `mod tests`), from its `///` and `#[...]` lines;
  an Elixir `def`/`defp`/`defmacro`/`defguard`/`defdelegate`/`test`,
  from its `@doc`/`@spec`/`@impl`/`@deprecated` lines, clauses side by
  side joined. A nested function's change shows the outer one whole. A
  long function shows whole too: a one-line change to Tauri's `run()`
  shows its 180 lines, as Code Reviewer would.
- **API.** `GET /api/projects/:id/code_changes`, `code_changes_list`,
  `codeChangesList`.
- **Page.** `lib/arc/code.css` (Code Reviewer's syntax colours and
  dotted grid, since removed), `lib/arc/syntax_highlight.js` and
  `lib/arc/components/CodeLines.svelte` copied as they were;
  `projects/code/components/` has `CodeFilesPanel`, `CodeFile`,
  `LineCounts` and `change_styles.js`. The changes load once; reload
  the page to see new ones.
- **After a look in the app** (2026-12-21): no dotted background, and
  no margin or padding left of the files panel.
- **The column moved to the right** (2026-12-27, the user's ask): the
  files and Reviews panels sit after the code, so the Code page looks
  like the Plans page's right column. On a phone they stay above the
  code. Their show and hide chevrons point the other way.

## Git menu (plan, 2026-12-21)

Code Reviewer's Git menu and status line on the Code page, beside its
title. Decided: all four actions; Merge and Turn into branch end the
project with a status; Commit takes a message alone (no history).

- **The status line**: the repository, the branch (yellow with
  changes, green when clean), ✔ staged, ✘ unstaged, ✂ untracked, ⚠
  conflicted, ↑↓ against the upstream. `services/git_statuses.rs`, as
  Code Reviewer's `git_status.rs`; read with the code changes, so the
  page loads once.
- **With uncommitted changes**: the counts, and **Commit**, which
  stages every change and commits it with the message written in its
  dialog. `POST /api/projects/:id/commits`.
- **When clean**: **Rebase onto** the base branch (aborted on a
  conflict, leaving the worktree as it was),
  `POST /api/projects/:id/rebases`; **Merge into** the base branch, a
  fast-forward, then the worktree removed and the branch deleted, the
  status `merged`; **Turn into branch**, the worktree removed and the
  branch kept, the status `closed`. Both stop the project's agents.
  `POST /api/projects/:id/merge` and `/close`, each an event on the
  project that changes its status. Code Reviewer offers the main branch
  as well as the base; Arc offers the project's base branch alone,
  since it always knows it.
- A merged or closed project's Code page says so instead of the
  changes. Commit, Rebase, Merge and Close run git on the server, so
  their routes take the bearer token alone.

### Built (2026-12-21), not yet checked in the app

- `services/git_statuses.rs`; `git_worktrees.rs` gained `commit_all`,
  `rebase`, `merge` and `remove` (from Code Reviewer's
  `git_worktree.rs`).
- `app_projects` statuses `merged` and `closed` (the column is text, so
  no migration). `projects::merge` and `projects::close` are updates
  of the status; git runs first, so a refusal (uncommitted changes, not
  a fast-forward) stops no agent. `app/projects_commits.rs` and
  `app/projects_rebases.rs`.
- The Code page: `GitMenu` and `GitStatusLine` in
  `projects/code/components/`, and `ChoiceMenu` and `MenuChoice`
  brought over to `lib/arc/components/`. Each action asks in a
  `ConfirmDialog`, which shows git's refusal; a commit or rebase then
  says what it did and reloads the changes.
- Left for later: the overview and the projects list don't show a
  merged or closed project's status yet, and New agent on one is
  refused by the server (its worktree is gone) rather than hidden.
