# Quick Agent: suggestions

Ideas left out of the first version (`docs/design/quick-agent.md`), to
discuss before building.

- Clear sends `/new` for Codex, if the Codex in use needs it.
- Choose the program a custom command runs (Claude Code, Codex, or
  other), rather than guessing from its name; and type prompts into a
  terminal whose program is neither.
- Move the Agents page's message and prompt components to `lib/arc/`,
  now that the Quick Agent's window shares them.
- Show in terminal, as the Agents page has it, from the settings page.
- A turn-off switch for the Quick Agent, so the server stops keeping it.
