# Plan: a section for planning large features

Brainstorm, started 2026-12-26. Only the "Decided" section below is
settled. Round 1's mockup is `docs/mockups/arc-plans/index.html`, with
Mechanisms (0) and nine UI directions. Round 2's mockup is
`docs/mockups/arc-plans/document.html`. It builds on direction 6, the
document. The user's example of the format is
`docs/mockups/arc-plans/example-plan/`.

## Decided (2026-12-27, by the user)

- **A plan always belongs to a project.** A project can have several
  plans.
- **Plans are kept in the project's artifacts directory by default.**
- **Every change is made through an agent in the UI.** The page doesn't
  write the files.
- **Open in editor** is a separate link, and a setting that each person
  configures for their own editor. It starts as vim, opened in a Rex tab
  of the current Rex session.
- **A Reload button** reads the files again after someone edits them.
- **A plan is a document first** (round 1's direction 6, document and
  margin). The plan is not a dashboard.
- **The format is example-plan's.** `plan.md` is the entry point. A `→`
  links to a detail file. Detail files are numbered, so folder plus
  number is unique. A section heading's `→` links to that folder's
  `00.md`, its index. `plan.md` doesn't name decision ids; it only links.
  The detail files hold the details, including the conversation that led
  to a decision. Their contents come in a later round. Extra files sit
  beside a detail file as `<n>.md.<name>.<ext>`, for example
  `01.md.screenshot.png`. Whether they're needed is still open.
- **`- [ ]` marks an item not agreed yet; a line with no box is settled**
  (the user's original intent, 2026-12-27; whether it scales is still
  open).
- **Detail files are often long**, many lines. Narrow side columns are
  likely too small for them and would be rarely used. Inline may be fine.

## Proposed after the user's notes (2026-12-27, not decided)

- **Keep `<n>.md.<name>.<ext>` for extra files.** The user chose it so
  that `01.md` sorts first in neovim, and is open to alternatives. Each
  alternative breaks that order. `01-x.png` sorts before `01.md`, because
  `-` comes before `.`. `01.data.html` sorts before `01.md`, because `d`
  comes before `m`. A `01/` folder is often listed above the files. The
  prefix also tells Arc which file owns an extra file.
- **The box holds only two states.** Discussing, and waiting on you, are
  the state of the line's agent, so they are never written. A dropped
  line leaves `plan.md` and stays in its folder's `00.md`. A reopened item
  gets its box back. An agent removes a box instead of writing `- [x]`,
  which GitHub shows as a third state.
- **`- ` on settled lines** everywhere, as Questions has, keeps lines from
  joining into one paragraph, and pairs with `- [ ]`.
- **Inline for a short look, and Wide for a long read.** Inline opens a
  long file at a fixed height, scrolling inside itself, with its header
  pinned and Show all. Wide (round 2's new tab 4) shows the file at
  reading width. plan.md becomes an outline on the left, with the open
  items marked, and the file's agent is on the right. Beside (now 4b)
  and stacked panes (5) could be dropped for being too narrow.

## Round 2 (document.html)

0. **The format**: how Arc reads each kind of line, and a few points in
   the example to decide (see below).
1. **Plans index**: a project's plans, each with its open count and last
   change. New plan is a page: name, what it's for, and an agent.
2. **Document and margin**: `plan.md` rendered, with each line's agent in
   the margin. Hover a line for Ask. Unchecked boxes mark what is open.
3. **→ opens inline**: the detail file unfolds under its line.
4. **→ opens beside**: the detail file opens in a pane next to the
   document, with its agent under it.
5. **→ stacks panes**: plan.md, then 00.md, then a detail file, from left
   to right.
6. **Walk the open items**: only the open items are lit, one at a time,
   in document order.
7. **What an agent changed**: the lines changed since you last read are
   marked, with the old text under them and the diff on demand.
8. **A detail file's page**: its own page, with the previous and next
   files in its folder.
9. **Settings: editor**: Open in editor, per person.

Ideas in round 2, not decided:

- **An item is known by its `→` link, not its line number.** A margin
  agent follows its item even when an agent rewrites the text.
- **An agent per detail file**, started from Ask on its line, plus **a
  plan agent** from the toolbar for changes across the plan.
- **An agent asks "Shall I record…?"**, and Yes is one click. Nothing is
  recorded without it.
- **A missing link is marked**: a `→` to a file that doesn't exist is
  struck through.

Points in example-plan to decide:

- Plain lines under `**Product**` join into one paragraph in markdown,
  including on GitHub. Bullets on every line, or blank lines between
  them, keep the lines apart.
- The overview's summary links `details/summary.md`, but there is no
  `details/` folder. Perhaps it should be `overview/01.md`.
- One requirement has `- [ ]`. Does an unchecked box mean "not agreed
  yet" for requirements too?
- Some links point at files that don't exist, and some files are linked
  twice. This may be on purpose in a placeholder.

## Round 1 notes

## The problem

- One chat holds 50 or more questions. Answers raise follow-up questions.
  Questions come up in the order they are thought of, not the order they
  can be answered, and some are left dangling.
- The plan files grow long, with history and implementation mixed in. A
  building agent skims them, then guesses or invents.

## Proposal for the mechanism (tab 0)

- **The files are the memory. Agent threads are disposable.** A thread
  exists to settle one question. What it settles is written to the files,
  and only when you accept it.
- **A fresh thread per question** (model B). Each one reads `plan.md`,
  `rules.md`, the question, and the decisions it depends on. It does not
  read the whole history.
- **A fork is a side trip** from a question's thread, to try an option
  out. A fork never writes a decision. What it finds is saved to `notes/`.
- **No branch or fork machinery at first.** Arc's New agent already covers
  fresh threads. A Fork button on any agent's page could come later: Arc
  already resumes with `claude --resume <id>`, and a fork adds
  `--fork-session`. Codex differs.
- **Presets get a Plan section**: Start a plan, Raise questions, Discuss
  `{question}`, Record as decided, Write the build plan, Cold read. This
  needs templated presets, which are already an idea in `arc-agents.md`.
  The conventions go to every plan agent the same way the artifacts
  directory does, through `--append-system-prompt`.

### The files

```
plans/<slug>/
  plan.md        goal, scope, who it's for (short)
  rules.md       R-1… requirements and guidelines
  questions.md   Q-1… each a heading with Status:, Level:, Raised by:, Blocked by:
  decisions.md   D-1… the answer, a one-line why, links to notes
  build.md       numbered steps, each with checks and the decisions it reads
  notes/         history, long reasoning, what forks found
```

A question's state: Open → Discussing → Proposed → Decided, plus Dropped.
Waiting is derived: a blocker isn't decided yet, so it is never written to
the file. You can skip Discussing by picking an option.

### Ordering

Next up shows Proposed questions first, since they are waiting on you. Then
it sorts by level (Product, Rules, Design, Build). Within a level, the
question that unlocks the most others comes first. Deferred questions go
last. (This is Q-7 in the sample plan, and it is not decided.)

### The build plan

`build.md` holds no history. Each step links the decisions it reads and
lists its checks. A **cold read** runs a fresh agent on `build.md` alone.
The agent lists every guess it would have to make, and those become new
questions. A step that links an undecided question is flagged.

## UI directions in the mockup

1. **Overview**: the shape at a glance, with progress by level, next up,
   recent decisions and the rules.
2. **Outline**: a tree grouped by level, indented by "raised by", with the
   selected question beside it.
3. **One at a time**: a queue of questions. Answer with keys 1 to 4,
   D (discuss) or S (later). Answering one unlocks what it raised.
4. **Question map**: a graph in four lanes. Lines show what raised what and
   what waits on what.
5. **Board**: columns by status. Proposed is your inbox.
6. **Document and margin**: `plan.md` rendered, with each question's agent
   in the margin, as Code reviews do on lines.
7. **Question page and threads**: the fresh thread, its fork, and the
   proposed change as a diff of the files, which you accept.
8. **Decision log**: decisions in the order they were made, with each why,
   and superseded ones struck through.
9. **Build plan**: the steps, the cold read, what is still undecided, and
   how much context a step's agent reads.

These directions can be combined. One possible pairing: Overview (1) as the
landing page, One at a time (3) as the main way to answer, the Question
page (7) when a question needs discussion, and Build plan (9) at the end.

## Reviews: several items in one agent (2026-12-27, the user's idea)

The user may discuss one item per agent, or pick 5 or 6 quick ones and
resolve them in one agent. This follows the reviews on the Code page
(`arc-code-reviews.md`). Round 2's tabs 10 to 12 explore it. Not decided:

- **Picking items into a draft review.** Picked items wait in the plan's
  draft review, `Review 3`, until Submit. There are three ways to pick:
  Select mode, which ticks open items; **+ Review 3** when hovering a
  line, in any view; and **Add the open ones** of a group. Each item may
  have a note, such as "I lean to 3".
- **Submit starts one agent**, `plan-review-3`. It gets every item
  numbered, with its line, its file and the note. The answers show in
  each item's margin as `Review 3 · #2`, and a chip on the line links to
  the review.
- **Quick answers** (tab 11): the draft shown as a sheet, where each item
  shows the options from its file's `## Options`. Pick one, or Discuss,
  and add a note. Submit tells the agent to record the picked options and
  to discuss the rest. A picked option is your answer, so nothing is
  settled without you.
- **A review's page** (tab 12), as on the Code page: the note, and each
  item with your note, the answer, Record and a reply. It has **Record
  all** for the agreed ones, and the plan's earlier reviews are listed
  beside it.

To decide:
- Can an item be in a review and also have its own agent?
- Is "Review" the right name, given the name it has on the Code page?
- Should answers be matched to items from the agent's transcript, as
  Code reviews are?

## Round 3: asking inline (inline.html, 2026-12-27)

What the user said:
- **Tinted backgrounds don't help.** Round 2's purple and green, for a
  selected, picked or changed line, are dropped. As on the Code page, the
  only status is the glow of a working agent.
- **Seeing the open agent sessions helps.** The person closes one,
  or marks an item resolved, themselves. The `- [ ]` already shows what
  isn't settled, and an agent can be told to remove it.
- **Explore Ask opening inline**, as on the Code page, not in a margin.
- **Put the summary in a right column**: the reviews and the outstanding
  questions. Perhaps move the Code page's left column to the right too,
  so the two pages look alike. This is not built in the app; it's a
  small change in `ProjectsCodeShowPage.svelte`.

What the mockup proposes (not decided):
- **Ask, shown when a line is hovered**, on plan.md or on an unfolded
  detail file, opens a box under the line. This is decided by the user:
  not the Code page's `+` in the left gutter, which suits code but not a
  markdown document. **Ask now** starts a review of one. **Add to Review 4**
  puts the ask in the draft review, which a bar at the bottom submits. An ask
  can also go to a review that is already open. So one at a time and
  several at once are the same thing: a review holds one ask or many.
- **An item's life**: draft, then working (it glows), then answered,
  then resolved. **Record and resolve** has the agent write the answer
  into the item's file, rewrite the line as settled and remove its
  `- [ ]`. **Resolve** only closes the item, and the box stays. **Close
  review** resolves every item of the review and stops its agent. Resolved
  items leave the document. They stay in the Reviews panel, struck
  through, and Show resolved brings them back.
- **An ask on a detail file's line** is anchored to the file and the
  line's text, as Code comments are. Its plan.md line then says "1 in its
  file".
- **The right column**: Reviews (each review, its agent, a row per ask),
  then Open (every `- [ ]` line by section, with the review it's in).
- **No review page.** Decided by the user: a review's agent opens on
  the Agents page, as a Code review's agent does. The review's name in the
  right column opens it there. The right column also has Record N, which
  records and resolves every answered ask, and Close.

- **Named Reviews, as on the Code page** (decided by the user), so the
  two pages work the same for people. The agents are `plan-review-N`.

## Round 4: every file is a page (pages.html, 2026-12-27)

Decided by the user:
- **The Code page's column is on the right** too. This is built in the
  app (`ProjectsCodeShowPage.svelte`), so the two pages look alike.
- **Open**, in the right column, lists each open line as text. It has
  no checkbox and no tag for the review an item is in. A click scrolls
  to the line.
- **No counts beside the headings**, since Open is the summary.
- **A review has only Close**, with no Record button. The person decides
  when something is settled, and asks the agent to check the line off
  if it isn't already. **Show resolved** becomes **Show closed**.
- **A review's name opens a review's page**, as on the Code page.
- **The ask box has one button, Add to review**, as on the Code page.
  Ask now and the "add to an open review" choice are gone.
- **Links click through** to the file's own page. The Ask box stays
  inline. A linked file's page loads just like plan.md's. It has a back
  button with a left chevron, as a Code review's page does. It has no
  Open panel. It has Ask on every line, the Submit bar with an optional
  note, and the Reviews panel with Submit and Close.
- **An ask's row in the Reviews panel opens the file it was made in**,
  at its line. This makes moving between plan.md and a linked file
  quick.

Kept from the Code page in the mockup (not discussed):
- Each answered ask has Reply and Resolve, and a resolved one has
  Reopen.
- Each draft ask has Edit and Delete.

## Build plan (2026-12-27)

The user asked to build round 4 (`pages.html`) as it stands, step by
step, with a commit per step, and nothing beyond what was discussed.
Their check of round 4: Reply, Resolve and Reopen on an answered ask,
and Edit and Delete on a draft, stay, as on the Code page.

A plan is a folder `plans/<slug>/` in the project's artifacts directory,
with `plan.md` as its entry point. Every read happens on the server's
disk, and a device asks the server, as Artifacts does.

1. **Read a plan, in core.** `plans::list`: the project's plans, each
   with its title (plan.md's `# ` line) and its open count. `plans::get`:
   plan.md as lines, and its Open list. `plans_files::get`: any file of
   the plan, as lines. The line parsing happens in Rust. A line is a
   heading, a group (a `**bold**` line alone), an item (a `- ` or
   numbered line; `- [ ]` makes it open), a quote, a paragraph, a code
   block or a table. Each line has its number, its source text, its
   HTML, and its `→` link resolved from the plan's folder. Links inside
   the HTML are rewritten so that the page opens them as plan files.
2. **API, Tauri commands and `lib/core`** for the reads in step 1.
3. **Pages.** A Plans tile in the project's gutter. The plans index.
   plan.md's page: its lines, the `→` that opens a file, the Open panel
   on the right, Reload. A file's page: back to plan.md and the same
   lines, with no Open panel.
4. **Open in vim.** The server opens a Rex window in the current Rex
   session, running vim on the file. It is on both pages.
5. **Reviews of a plan, in core**, reusing Code reviews' tables and
   machinery: a comment on a line of a plan file, the draft, Submit with
   a prompt for plans, answers read from the agent's transcript,
   replies, Resolve, and comments that follow their line by its text.
6. **API, commands and `lib/core`** for step 5.
7. **Asking on the pages.** Ask shown on hover, the box with Add to
   review, draft asks with Edit and Delete, the Submit bar with a note,
   the Reviews panel, answers with Reply, Resolve and Reopen, folding
   read answers, and the glow. An ask's row opens its file at its line.
8. **Close and Show closed.** Close resolves a review's asks and stops
   its agent. Show closed lists the closed reviews.
9. **A review's page**, as on the Code page, reached from its name.

## Built

- **Steps 1 and 2, reading a plan** (2026-12-27). `app/plans.rs` lists
  the project's plans (`plans/*/plan.md`) with their titles and open
  counts, and reads plan.md with its open lines by section.
  `app/plans_files.rs` reads any file of a plan as lines, and resolves
  each `→` link from the plan's folder. Links in a line's HTML become
  `#plan-file:<path>` or `#plan-artifact:<path>`. The routes are
  `GET /api/projects/:id/plans`, `/plans/:plan` and
  `/plans/:plan/files/*path`, with the Tauri commands `plans_list`,
  `plans_get` and `plans_files_get`.
- **Step 3, the pages** (2026-12-27). The Plans tile comes after Project.
  The pages are `/projects/:id/plans`, `/projects/:id/plans/:plan` (with
  the Open panel on the right) and `/projects/:id/plans/:plan/files/*path`
  (with a back link to plan.md). A link to a file of the plan opens as a
  page of the app.
- **Step 4, Open in vim** (2026-12-27). `app/plans_editor_windows.rs`
  runs `rex window new <file> --cwd <folder> -- vim <file>`, in the Rex
  session the server runs in when it has one (`REX_SESSION`), else in
  the session Rex picks. It is a POST by the bearer token alone, as Show
  in terminal is, so it works from the desktop app and not from a
  browser.
- **Step 5, reviews of a plan in core** (2026-12-27). As the user chose,
  one migration adds `app_reviews.plan`, the plan's folder name, empty
  for a Code review. A comment with `plan` is checked against the plan's
  file and goes into the user's draft review of that plan. It keeps the
  line's text, with no commit. Code's lists, draft and answers leave
  plan reviews out. `reviews::list_in_plan` and
  `reviews_answers::list_in_plan` give a plan's own. Places are read
  from the plan's folder. The prompt says it is a review of the plan,
  names the plan's folder, and says `- [ ]` is not agreed yet and that
  checking a line off removes it. Numbers stay shared across the
  project.

- **Step 6, API, commands and `lib/core`** (2026-12-27).
  `GET /api/projects/:id/plans/:plan/reviews` and `/reviews_answers`,
  with the Tauri commands `reviews_list_in_plan` and
  `reviews_answers_list_in_plan`. A new comment's `plan` goes through the
  existing `POST /api/projects/:id/reviews_comments`. Submit, get,
  replies and resolve are the Code page's routes, unchanged.
- **Step 7, asking on the pages** (2026-12-27). The Code page's comment
  boxes, Reviews panel and Submit bar moved to `lib/arc/reviews/`, so
  both pages share them. The panel's link to a review's page, and the
  bar's presets, became options, and Plans showed no presets (it does since round 5). The
  sentences about a gone line no longer say "the code".
  `projects/plans/components/PlanDocument.svelte` holds a file's
  document and its reviews, and both plan pages use it. Ask shows on a
  hovered line. Comments show under the last line at or before their
  own, so a comment in a code block shows under the block. A row in the
  Reviews panel opens its comment's file at the comment (`?comment=<id>`).
- **Step 8, Close** (2026-12-27). `reviews::close` resolves a sent
  review's open comments and stops its agent. It is
  `POST /api/reviews/:id/close`, by the bearer token alone, and only the
  review's writer may close it. A review whose comments are all resolved
  is closed. The panel lists closed reviews after Show closed.
- **Step 9, a review's page** (2026-12-27). It is
  `/projects/:id/plans/:plan/reviews/:review_id`, as on the Code page,
  with Close, Open the agent, and Show in the plan. Each comment shows
  its line's text, since plan lines aren't code. The messages box about
  the whole review moved to `lib/arc/reviews/` too.
- **A sample plan** to try the pages: `docs/mockups/arc-plans/sample-plan/`,
  made from round 4's data. Copy it to `<artifacts>/plans/plans-in-arc/`.

## Round 5: starting a plan (2026-12-27)

Decided by the user:
- **Presets have a Plans section**, beside Agents, Code and Artifacts.
  Arc ships planning sessions there: Interview, Raise questions,
  Discuss the open items, Write the build plan and Cold read. They also
  show on a plan review's Submit bar.
- **The plan format is Arc's, not a preset.** Arc tells every agent how
  a plan's files are written, beside the artifacts directory, through
  `--append-system-prompt` (Codex: `developer_instructions`). The
  presets only say how the session goes, and None is a choice.
- **The flags stay.** A custom start command must pass Arc's arguments
  on (`"$@"`). The user will check this on their other workstations.
- **A New plan page**: a name, which gives the plan's folder, the Plans
  presets as chips that fill the prompt box, as elsewhere in the app,
  the prompt, and the agent. Start plan opens the agent's page.
- **Arc may write a plan's first files.** "Every change through an
  agent" was for the first version's simplicity, not a design rule. New
  plan writes `plan.md` with its title before the agent starts.
- **A Plans panel on the project's page**, beside Agents and Artifacts.

Build plan, a commit per step:
1. The Plans section of presets, with the shipped planning presets.
2. The plan format in every agent's instructions.
3. New plan in core, the API, the Tauri command and `lib/core`.
4. The New plan page.
5. The Plans panel on the project's page.

Built:
- **Step 1, presets** (2026-12-27). `PromptPresetSection::Plans`, and
  a Plans checkbox in Settings → Presets. Saved presets with none in
  Plans, as saved before Plans existed, get the shipped Plans presets.
  The plan pages' Submit bars show the Plans presets.
- **Step 2, the plan format** (2026-12-27). `plans::instructions` says
  how a plan's files are written, and `agents::artifacts_instructions`
  ends with it, so every agent is told, and told again on resume.
- **Step 3, New plan in core** (2026-12-27). `plans::create`, on the
  server: the name gives the folder (`Billing v2` is `billing-v2`), and
  a folder taken is refused. It writes plan.md with the title and an
  Overview, Requirements and Questions section, each with its `00.md`,
  and the prompt in `plan-prompts/<slug>.md`. The agent, `Plan <slug>`,
  starts with the prompt (`agents::create_with_first_prompt`). When it
  doesn't start, the folder is removed. `POST /api/projects/:id/plans`
  takes the bearer token alone, as New agent does, with the Tauri
  command `plans_create` and `plansCreate` in `lib/core`.
- **Step 4, the New plan page** (2026-12-27). `/projects/:id/plans/new`,
  from New plan on the plans index: the name, the Plans presets as chips
  that fill the prompt box, the prompt (optional: left blank, the agent
  asks what the plan is for), and the agent and its terminal. Start plan
  opens the agent's page. A plan can't be named `new`, which the page's
  path uses.
- **Step 5, the Plans panel** (2026-12-27). On the project's page,
  first, as Plans is the first section after Project: the five last
  changed plans with their open counts, New, and All plans. It is asked
  again as the Artifacts panel is, since agents write plans.

## Not built: possible next steps

Each of these came up in the brainstorm or while building, and none was
asked for:

- **Open the review from a plan review's agent page.** The agent page
  finds its review in the Code page's list, which leaves plan reviews
  out. This needs a lookup of a review by its agent.
- **Open in editor as a person's setting**, with other editors than vim
  in Rex. Step 4 opens vim only, as agreed for the start.
- **A Plans section in Settings → Presets.** The Submit bar shows none
  on Plans for now (round 1's Start a plan, Raise questions, and so on).
- **New plan**, a page that starts an agent to write a first plan.md
  (round 2's tab 1). For now, an agent is asked on the Agents page.
- **Extra files** (`01.md.screenshot.png`) shown under their file. Today
  a link to one opens it on the Artifacts page.
- **Marking lines an agent changed** since you last read them (round 2's
  tab 7).
- **Reading again on its own.** Plans read their files on Reload only;
  answers already come every 2 seconds.

## Open questions for you

- None open from the build. The ones above are suggestions to decide on.
