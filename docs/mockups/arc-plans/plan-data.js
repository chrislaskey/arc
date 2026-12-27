// The sample plan's files, shared by document.html (round 2) and inline.html (round 3).
// The format is example-plan's: plan.md links each line to a numbered detail file.
const PLAN_DIR = "plans/plans-in-arc";
const PLAN_MD = `# Plans in Arc

## Overview [→](overview/00.md)

> A project's plans are markdown documents an agent writes with you, one question at a time, ending in a short build plan an agent can follow exactly. [→](overview/01.md)

## Requirements [→](requirements/00.md)

**Product**
A plan belongs to a project, and a project can have several plans [→](requirements/01.md)
Every change to a plan is made by an agent; the page only asks [→](requirements/02.md)
A plan reads well as plain markdown, without Arc [→](requirements/03.md)

**Files**
Plans are kept in the project's artifacts directory by default [→](requirements/04.md)
- [ ] A detail file keeps the conversation that led to its answer [→](requirements/05.md)

## Questions [→](questions/00.md)

**Product**
- The plan is a document first; dashboards can come later [→](questions/01.md)
- Open in editor is a person's setting; it starts as vim in a Rex tab [→](questions/02.md)
- [ ] What does a section's 00.md hold? [→](questions/03.md)
- An unchecked box is not agreed yet; no box is settled [→](questions/04.md)

**Design**
- [ ] Where does a →'s file open: inline, beside, or on its own page? [→](questions/05.md)
- [ ] One agent per detail file, or one per plan? [→](questions/06.md)
- [ ] How are an agent's edits shown to you? [→](questions/07.md)

**Backend**
- [ ] Does Arc notice changed files, or only on Reload? [→](questions/08.md)
- [ ] Extra files: keep <n>.md.<name>.<ext>, or another name? [→](questions/09.md)

## Options [→](options/00.md)

**Option 1** The document with agents in the margin, as Code reviews do on lines [→](options/01.md)
**Option 2** A dashboard of questions by status [→](options/02.md)
`;
const FILES = {
  "overview/00.md": `# Overview

The why, and who it's for. plan.md holds the one-line summary; this file is the long form.

## Why
Planning a large feature in one chat loses the picture after ~50 questions. Answers raise follow-ups, which get answered out of order or not at all.

## Who it's for
You, working with agents on a project in Arc. Other agents that later build from the plan.`,
  "overview/01.md": `# Summary

A plan is a folder of markdown. **plan.md** is the entry point: one line per requirement, question and option, each linking to a numbered detail file.

## Conversation
**You**: I want to walk through markdown plan files visually, in a logical order.
**plan-agent**: Then plan.md stays short, and the detail goes behind each →.`,
  "requirements/00.md": `# Requirements

Requirements are what must be true when the feature is built. Each links to its detail.

1. [A plan belongs to a project](01.md)
2. [Every change is made by an agent](02.md)
3. [Reads well without Arc](03.md)
4. [Kept in the artifacts directory](04.md)
5. [A detail file keeps its conversation](05.md)`,
  "requirements/01.md": `# A plan belongs to a project

A project can have several plans. Each plan is a folder under the project's artifacts directory, \`plans/<slug>/\`.

## Conversation
**You** (Dec 27): Plans always belong to a project, and there can be more than one plan in a project.`,
  "requirements/02.md": `# Every change is made by an agent

The page never writes a plan's files. It asks an agent, and shows what the agent changed. Open in editor is the way to edit by hand, with Reload after.

## Conversation
**You** (Dec 27): To start we can make all changes through agent in the UI.`,
  "requirements/03.md": `# Reads well without Arc

The files must make sense on GitHub or in vim. Arc adds the margin, the counts and the agents; nothing in the files needs Arc.`,
  "requirements/04.md": `# Kept in the artifacts directory

By default, \`<artifacts>/plans/<slug>/\`. The Artifacts page lists them too.

## Conversation
**You** (Dec 27): Plans can belong in the artifacts directory by default.
**plan-requirements-04**: Recorded. "By default" leaves room for keeping one in the worktree later.`,
  "requirements/05.md": `# A detail file keeps its conversation

## Conversation
**You**: Capture the details including the chat/prompt conversation that led to the decision.
**plan-requirements-05**: Should it be the whole transcript, or a summary of the turns that mattered? The agent's transcript is already kept by Arc.`,
  "questions/00.md": `# Questions

Every question raised, including ones not in plan.md. A question leaves plan.md when it is dropped, and stays here.

1. [Document first](01.md): answered
2. [Open in editor](02.md): answered
3. [What 00.md holds](03.md)
4. [Unchecked requirements](04.md)
5. [Where a → opens](05.md)
6. [Agents per file or plan](06.md)
7. [Showing an agent's edits](07.md)
8. [Noticing changed files](08.md)
9. [Extra files](09.md)
10. ~~Plans across repositories~~: dropped, "a plan belongs to a project"`,
  "questions/01.md": `# The plan is a document first

## Answer
A document: plan.md rendered, with agents in the margin. Dashboards can come later, built from the same files.

## Options
1. Document with margin (chosen)
2. Overview dashboard
3. One question at a time

## Conversation
**You** (Dec 27): After seeing the mockups I gravitate towards 6. It feels like an enhanced document view, not a dashboard.`,
  "questions/02.md": `# Open in editor

## Answer
A person's setting: the command that opens a file. It starts as vim, in a new Rex tab in the current Rex session.

## Conversation
**You** (Dec 27): A separate link to open the file in IDE, an application setting so different people can configure different IDEs.
**plan-questions-02**: Recorded as a person's setting, not the community's, since editors differ by person.`,
  "questions/03.md": `# What does a section's 00.md hold?

## Options
1. **The full list**: every item of the section, including dropped ones, with a line each.
2. **The section's guidelines**: how items in this section are written.
3. **Both**: the list, then the guidelines.

## Conversation`,
  "questions/04.md": `# An unchecked box is not agreed yet; no box is settled

## Answer
\`- [ ]\` marks an item not agreed yet, in every section. A line with no box is settled. An agent never writes \`- [x]\`: it removes the box, and the line's text becomes the answer.

## Conversation
**You** (Dec 27): In my original plan, I treated \`- [ ]\` open checklists as items not yet agreed on, and anything that doesn't have one as settled/decided.
**plan-questions-04**: Discussing and waiting on you then come from the line's agent, not the file. Dropped lines leave plan.md and stay in 00.md.`,
  "questions/05.md": `# Where does a →'s file open?

Detail files are often long: the question, its options in depth, notes on how it would be built, and the conversation that led to the answer. A file of 100 to 300 lines is normal. Whatever opens it has to be wide enough to read it comfortably, and must not lose your place in plan.md.

## Context
plan.md is the summary: one line per item. The detail file is where the reasoning lives. You read plan.md top to bottom to see the shape, and dip into detail files when a line needs more. Most dips are short: read the options, answer, go back. Some are long: a real discussion with an agent, over many turns.

The page should make the short dip cheap and the long one comfortable.

## Options

### 1. Inline, under its line
The file unfolds under its line, at the document's full width, and folds back. For a long file, it opens at a fixed height and scrolls inside itself, with its header pinned, and Show all lets it run to its full length.

Good for the short dip: you never leave the document. A long file at full length pushes the rest of plan.md far down, so the fixed height is the default.

### 2. Beside the document
A pane to the right, about 460 pixels wide, with the file's agent under it.

Too narrow for a long file: lines wrap, tables and code blocks scroll sideways, and the conversation is squeezed under it. Probably rarely used.

### 3. Wide, with plan.md as an outline
The file takes the reading width. plan.md shrinks to a narrow outline on the left: its sections and one short line per item, with the open ones marked, so you keep your place and can jump to the next file. The file's agent sits in the margin on the right, as on the document.

Good for the long read and the long discussion. Esc or the outline's title goes back to the document, at the same line.

### 4. On its own page
The file as a page of its own, linkable, with the previous and next files of its folder. Much like 3, without the outline.

### 5. In panes stacked to the right
Each → opens a pane to the right. Narrow panes have the same problem as 2.

## Notes
- Whichever it is, Open in editor and Ask stay in the file's header.
- Extra files (\`05.md.*\`) show at the end of the file.
- A link from one detail file to another opens in the same place, with Back.

## Conversation
**You** (Dec 27): The linked files will often have lots more details and many lines, so we should keep that in mind in the UI.
**plan-questions-05**: Then inline needs a fixed height that scrolls, and beside is too narrow for most files. I'd add a wide view, with plan.md as an outline beside the file.
**You**: Inline might be fine but opening the linked files in smaller side columns may be too small and not used frequently.
**plan-questions-05**: Agreed. That leaves inline for the short dip and wide for the long read. Beside and stacked panes could be dropped.
**You**: What about a page of its own?
**plan-questions-05**: Wide is that page, with the outline added. It can have its own URL, so a link to a detail file opens it there.`,
  "questions/06.md": `# One agent per detail file, or one per plan?

## Options
1. **Per detail file**: a fresh agent reads plan.md and that file.
2. **Per plan**: one agent, every conversation.
3. **Both**: a plan agent for whole-plan changes; one per file for each question.`,
  "questions/07.md": `# How are an agent's edits shown to you?

## Options
1. Changed lines are marked until you read them
2. A diff to accept, before the files change
3. Nothing: Reload shows the new text`,
  "questions/08.md": `# Does Arc notice changed files, or only on Reload?`,
  "questions/09.md": `# Extra files: keep <n>.md.<name>.<ext>, or another name?

As example-plan does: \`01.md.screenshot.png\`, \`02.md.data.html\`. The name keeps the markdown file first in a file tree sorted by name.

## Options
1. **Keep \`01.md.<name>.<ext>\`** (recommended): \`01.md\` always sorts first, and every file starting \`01.md.\` belongs to it, without guessing.
2. **\`01-<name>.<ext>\`**: \`-\` sorts before \`.\`, so these come before \`01.md\`.
3. **\`01.<name>.<ext>\`**: \`01.data.html\` sorts before \`01.md\`.
4. **A folder \`01/\`**: file trees often list folders first, away from \`01.md\`.

## Conversation
**You** (Dec 27): I did it that way so it'd be in alphabetical order with the markdown file always first in my IDE (neovim). Open to alternatives.`,
  "options/00.md": `# Options

Researched approaches, the chosen one first.`,
  "options/01.md": `# The document with agents in the margin

plan.md rendered as a document. Each line with a → can have an agent beside it, in the margin, as Code reviews put agents beside lines of code.

## Why it was chosen
It reads like the file, not a dashboard.`,
};
const EXTRA_FILES = { "options/01.md": ["screenshot.png"], "requirements/04.md": ["layout.html"] };

