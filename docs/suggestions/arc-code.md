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
- **A files panel on the left**: a rounded section on the dotted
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

(Filled in as the steps land.)
