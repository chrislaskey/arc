# Arc: reviews on the Code page (plan)

Status: built, all eight steps (2026-12-22), not yet checked in the
app; see "Built". The answers question and the tables were agreed the
same day. It covers commenting on lines of the Code
page, `/projects/:id/code`, in reviews, each answered by an agent of its
own. The flow was settled in mockups: `docs/mockups/arc-code-reviews/`
(the chosen flow, round 3) and `docs/mockups/arc-code-conversations/`
(the first round, the other flows). It builds on `arc-code.md` (the
Code page) and `arc-agents.md` (agents).

## The flow

- **Comment on a line.** Hovering a line of the diff shows a `+` at its
  left. It opens a comment box under the line, the code's full width.
  Clicking a line number, then shift-clicking another, selects a range
  first. Only the new side's lines take comments (context and added
  lines).
- **Comments wait in a draft review.** A new comment goes into the
  project's draft review, the next number (`Review 3`). It is not sent:
  it can be edited or deleted.
- **Submit sends the review.** The bar at the bottom of the code, and
  the review in the sidebar, have Submit. The bar has an optional note
  for the whole review. Submit starts an agent for the review, in the
  project, named `Review 3`, and gives it every comment: numbered, with
  its file, line, commit, the code of its line and the question. The
  next comment starts the next draft.
- **Answers show on their lines.** Each comment shows its agent's
  answer under it. Replying in a comment sends the reply to the same
  agent, marked with the comment's number. Resolve hides the comment
  from the code. A comment that has been read collapses to one line;
  a click opens it.
- **The only status is the glow.** A comment glows, as the agent page's
  status bar does, while its answer is coming. Its review glows in the
  sidebar while any of its answers is coming. No badges, colours or
  dots.
- **The sidebar's Reviews panel**, under Files, its own panel: each
  review, newest first, by name, then one row per comment,
  `agents_prompts.rs:14`, which jumps to it. Resolved rows are struck
  through. A review whose comments are all resolved stays, so its page
  can still be opened.
- **A review's page**, `/projects/:id/code/reviews/:review_id`: its
  comments only, each with the 3 lines above it, its answers and its
  reply box, and at the top the note and the messages about the whole
  review. A draft review's page has the same Submit bar at the bottom as
  the Code page. A review's name opens it.
- **A review's agent** is an agent of the project like any other: it is
  on the Agents page, and its page shows its transcript as it is, with
  the prompt Arc typed. A message written there is about the whole
  review, and shows at the top of the review's page.
- **When the code changes**, a comment follows its line: by its text,
  nearest the old line. A line whose text changed a little (a similar
  line within 4 lines) shows the old and new code in the comment, with
  Ask again. A line that is gone shows the comment where it was, with
  the old code and Ask again.

## Data

Online tables, as projects and agents are: the server holds them, a
device asks it (the server is the source of truth, see "Data" in
`arc-projects-and-review.md`).

- `app_reviews`: `project_id`, `user_id`, `number` (1, 2, 3 in the
  project), `note`, `agent_id` (set at submit), `submitted_at`.
- `app_reviews_comments`: `review_id`, `path`, `line`, `end_line`,
  `line_text` (the code of `line` when commented, to follow it later),
  `commit_sha` (the worktree's HEAD then), `body`, `resolved_at`.
- `app_reviews_messages`: what the person sent the agent after the
  submit: `review_id`, `comment_id` (none for a message about the whole
  review), `body`. Kept so a reply shows under its comment and its
  answer can be found.

The agent's answers are not stored. They are read from its transcript,
as the agent page reads it, see "Answers" below.

## Answers

How an answer is matched to its comment. Decided 2026-12-22: option 1,
from the transcript. The options were:

1. **From the transcript (chosen).** The submit prompt asks the
   agent to answer each comment under its own heading, `## 1`, `## 2`.
   A reply is typed as `On 2 (agents_prompts.rs:14): …`, and its answer
   is the agent's text after that prompt. Arc finds the prompts it typed
   in the transcript by their text. Nothing new for the agent to learn;
   the agent page and the Code page show the same words. When the agent
   skips the headings, its whole answer shows at the top of the review's
   page.
2. **Files the agent writes.** The prompt asks the agent to write each
   answer to `reviews/3/1.md` in the project's artifacts directory. The
   match is exact, but every answer is a tool call, and the answers are
   not in the transcript's text.
3. **A command the agent runs**, `arc reviews answer 3 1 "…"`, through
   the server's API. The most exact, and the most to build: a CLI, and a
   token in the agent's terminal.

## Steps

1. **Plan** (this doc) and the mockups.
2. **Core: the tables.** `app_reviews` and `app_reviews_comments`
   (`app_reviews_messages` comes with step 6, which uses it): migrations, `data/` contexts, online tables
   (`app/reviews.rs`, `app/reviews_comments.rs`). A comment is created,
   edited and deleted in the draft review, made with the first comment.
   Tests.
3. **API, commands and `lib/core`.** `GET /api/projects/:id/reviews`
   (each review with its comments), comment create, update, delete and
   resolve; the Tauri commands; both `lib/core` files.
4. **The Code page: comments and drafts.** The `+`, the comment box,
   draft comments under their lines, the Reviews panel. (The Submit bar
   comes with step 5, which makes it work.)
5. **Submit.** Starts the review's agent with the prompt, sets
   `agent_id` and `submitted_at`. Tests with a fake terminal.
6. **Answers.** Read from the agent's transcript, per comment; a comment
   working until its answer comes; the glow. Replies (typed into the
   agent's terminal) and Resolve. Read comments collapse (kept on the
   device).
7. **The review's page**, with the Submit bar for a draft, and the
   messages about the whole review.
8. **Following lines.** `code_changes` places each comment on the
   current diff: same, changed or gone, with Ask again.

## Built

- **Step 2, the tables** (2026-12-22). `app_reviews` and
  `app_reviews_comments`, with their `data/` contexts. Reviews have no
  events of their own yet: the server makes a person's draft with their
  first comment in a project (`app/reviews_comments.rs`), numbered one
  past the project's highest. `reviews::list` answers each review the
  person sees (every submitted one, and their own draft) with its
  comments. A comment's file must be one the branch changed and still
  has; the server keeps its line's text and the worktree's `HEAD`
  (`git_diffs::head_commit`). Update and delete only in a draft, resolve
  only once submitted (built, refused until step 5 submits).
- **Step 3, API, commands and `lib/core`** (2026-12-22).
  `GET /api/projects/:id/reviews` (`reviews_list`, `reviewsList`);
  `POST /api/projects/:id/reviews_comments` (`reviews_comments_create`),
  `GET`, `PUT` and `DELETE /api/reviews_comments/:id`
  (`reviews_comments_update`, `reviews_comments_delete`), and
  `PUT /api/reviews_comments/:id/resolved` with `{resolved}`
  (`reviews_comments_resolve`). A device asks the server for each, tested
  through `ServerWithReviewRoutes`.
- **Step 4, the Code page: comments and drafts** (2026-12-22).
  `CodeLines` takes optional `onaddcomment`, `onselectline`, `selected`
  and a `belowLine` snippet, drawn at the box's visible width while the
  code scrolls sideways. A line's + opens `ReviewsCommentForm` under it;
  its new line number selects it, shift-click a range, and a + inside
  the selection comments on the range. `ReviewsCommentBox` shows a
  comment under its last line, or after the file's lines when the diff
  no longer shows that line: a draft's with Edit and Delete, a sent
  one's with Resolve. `ReviewsPanel` sits under Files in the sticky
  right column (on the left until 2026-12-27), which hides with the files; a row shows its comment, a
  resolved one too, with Reopen.
- **Step 5, Submit** (2026-12-22). `reviews::submit` is an update of
  `app_reviews` (`note`, `submitted_at`), now an online table too. Applied
  on the server, it writes the prompt to
  `<artifacts>/reviews/<number>/prompt.md`, starts a Claude agent named
  `Review <number>` (in Rex when the server has it, else tmux) with
  `claude --session-id <id> "$(cat '<prompt file>')"`, then keeps the
  agent's id. `agents::start_in` is the part of an agent's create that
  starts it, shared with the review, which records its own event. The
  prompt says what the review is, asks for an answer per comment under
  `## 1`, `## 2`…, without changing files unless asked, then the note
  and each comment: `## 1. path:line (at <commit>)`, its lines as the
  working tree has them now, in a fence, and its words.
  `GET /api/reviews/:id` (`reviews_get`), `POST /api/reviews/:id/submit`
  with `{note}`, by the bearer token alone (`reviews_submit`). The Code
  page has the Submit bar under the code, with the note, and Submit in
  the Reviews panel; once sent, a banner links to the agent.
  The command's `"$(cat …)"` needs a POSIX-style shell: bash, zsh, or
  fish 3.4 and later.
- **Step 6a, answers and replies in core** (2026-12-22).
  `app_reviews_messages` keeps what the person sent a review's agent
  after the submit, and the prompt Arc typed for it:
  `On 2 (path:line): …` for a reply, the text alone for a message about
  the whole review (`app/reviews_messages.rs`, typed into the agent's
  terminal as the event is applied, through `agents_prompts::create_for`).
  `app/reviews_answers.rs` reads the agent's transcript, cuts it at each
  prompt, cuts the answer to the review's prompt at its `## N` headings
  (`#` to `###`, `N.`, `N)` and `N:` too), and finds each message's
  answer by its prompt's text. The text before the first heading, an
  answer with no headings, and prompts typed elsewhere (the agent's page)
  are about the whole review. A comment is being answered while its last
  prompt has no answer and the agent is busy, or the prompt isn't in the
  transcript yet. `GET /api/projects/:id/reviews_answers` (sent reviews
  with an open comment), `GET /api/reviews/:id/answers`, and
  `POST /api/reviews/:id/messages` by the bearer token alone.
- **Step 6b, answers on the Code page** (2026-12-22). The page asks for
  the answers every 2 seconds while it is visible, as the agent page
  does. A sent comment's box shows the agent's answers (its Markdown as
  the server's HTML) and the replies, a reply box (Send, or Cmd+Enter),
  Resolve, and Collapse once it has an answer. A collapsed comment is
  one line until its next answer; how many answers were read is kept
  on the device (`localStorage`). While an answer is coming the box
  glows, and so does its review in the Reviews panel. The glow moved
  from `AgentStatusBar.svelte` to `lib/arc/agent_busy.css`, as
  `.agent-busy` in the box's own radius. File boxes no longer clip
  (`overflow-hidden`), so the glow shows.
- **Step 7, the review's page** (2026-12-22).
  `/projects/:id/code/reviews/:review_id`
  (`ProjectsCodeReviewsShowPage`): for a sent review, the note and the
  messages about the whole review at the top, with a box to write one
  (`ReviewsGeneralBox`); then each comment, its path and lines, the 3
  lines above it and its own as the diff shows them now (`CodeLines`),
  and its box, as on the Code page. A comment the diff no longer shows
  has its kept line's text instead. A draft's page has the Submit bar.
  Show in Code opens the Code page at `?comment=<id>`, which shows that
  comment. A review's name in the Reviews panel opens its page, and a
  review's agent page has Open the review. Reviews whose comments are
  all resolved stay in the panel, to open their page.
- **Step 8, following lines** (2026-12-22). `app/reviews_places.rs`
  places each comment in the working tree by its kept first line's
  text: the same line, else the nearest line with that text (moved),
  else the line within 4 whose words are most alike, at least 35% shared
  (changed), else gone, placed after the line before where it was.
  `reviews::list` and `get` answer `places` beside the comments. The
  Code page, the Reviews panel and the review's page show each comment
  at its place. A changed or gone line says so in the comment, with the
  old and new code. Ask again sends a reply with `follow_line`, which
  first moves the comment to its line as it is now, at the worktree's
  commit then.

## Ideas (not planned)

- The review prompt, and the reply and Ask again prompts, are English
  for the agent; the person's words are in their language.
- The glow of a comment is clipped a little at its sides, inside the
  code box that scrolls sideways.
- A review whose agent was stopped can't take replies; Continue on its
  agent page starts it again.
