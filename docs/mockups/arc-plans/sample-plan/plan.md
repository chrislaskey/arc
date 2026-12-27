# Plans in Arc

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
