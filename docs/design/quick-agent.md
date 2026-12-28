# Quick Agent

A shortcut anywhere on the Mac, ⌃⌘T unless changed, opens a small
window near the top of the screen, like Spotlight. It shows the Quick
Agent: one coding agent, always running on the server, for quick
questions that need no project. The window shows its status and
messages, and a box for the next prompt.

Planned in `tmp/test-plans/plans/quick-picker-feature-v1-1/` (the
artifacts directory). Built 2026-12-27.

## What it is

- **One agent**, with one terminal and one session. It is no row of
  `app_agents` and has no project or port.
- **On the server.** Arc's server runs every terminal. The window only
  shows the agent, as the Agents page does a project's.
- **Its terminal** is a Rex session labelled `Arc`, window `Quick
  agent`, when Rex is installed on the server. Otherwise it is a tmux
  session named `arc-quick-agent` (numbered when taken).
- **It starts** in the working directory, by default `~/.arc`, created
  when missing. Not `~`: Claude Code asks again at each start whether to
  trust the home folder, and its Yes lasts one session. Files pasted,
  dropped or attached go in its files directory, by default
  `~/.arc/quick-agent/`: images in `prompt-images/`, other files in
  `prompt-files/`, as for project agents. The directory is in
  `$ARC_QUICK_AGENT_DIRECTORY`, and `claude` and `codex` are told of it
  in their instructions.
- **Its start command** is `claude`, `codex` or a custom command.
  `claude` gets a session id Arc picks. A custom command is typed as it
  is. It is taken for Codex when its program is named `codex`, else for
  Claude Code, to find its process and transcript.

## When it starts

- **The first time** the window asks for its messages. The Mac app
  loads the window's page hidden at startup, so this is when the Mac
  app first opens.
- **From then on** the server task `QuickAgentKeeper`
  (`core/src/app/server_tasks.rs`) looks every 10 seconds. When the
  terminal is gone, as after a restart of the machine, it starts a new
  one. It resumes the session for `claude` (`--resume <id>`) and
  `codex` (`resume <id>`) when the start command is the same as before.
  A custom command starts fresh.
- **Not before the first time.** So a server that never showed the
  window starts nothing. A test's server is one.
- **Restart**, on the settings page, ends the terminal and starts a new
  one with the saved settings, as a new session.
- Starts never overlap: they wait on `ServerState::quick_agent_starts`.

## Where things are kept

- **On the server**, in its own `device_settings` table, under keys of
  the Quick Agent's: `quick_agent_settings` (start command, custom
  command, working directory, files directory) and
  `quick_agent_terminal` (the terminal's ids, its command and program,
  and the agent's session id). The session id is updated when the
  status reports another, as after `/clear`.
- **On the Mac**, the shortcut, in `quick-picker.json` in the app's
  data directory, beside `device.db`. It is the device's, not an
  account's: it is registered at startup, before anyone signs in. (The
  plan said `device_settings`, but on a device that table is in each
  account's database.)

## The window

The template's quick picker, its example files rewritten
(`tauri/src/quick_picker/`, `svelte/src/quick-picker/`): a
non-activating `NSPanel` that takes keystrokes while the app in front
stays in front.

- It opens centred near the top of the screen the pointer is on.
  Escape or a click elsewhere closes it. The agent keeps working.
- It shows the name, the status badge, the messages (oldest first,
  scrolled to the newest) and the Agents page's prompt form, without
  presets.
- **Send** types the prompt into the terminal and keeps the window
  open. **Clear** sends `/clear`, for every start command. The window
  then hides the messages it showed. Claude Code reports its new session
  id in its status file, and the server then reads the new transcript.
  Until then, the old messages would come back without this.
- The messages are asked for at each opening and every 2 seconds while
  it is open.
- Signed out, it says so, and Open Arc brings the app's window to the
  front on the accounts page.

The header has an icon left of the avatar that opens it, in the Mac app
alone; its tooltip names the shortcut. On small windows it is in the
Menu sheet. A browser and the phone app have no window and show no link.

## Settings page

`/settings/quick-agent/edit`, linked from Settings in the Mac app:

- **Shortcut**: click the box and press the new one: ⌃, ⌥ or ⌘ with a
  key. It is registered at once in place of the old one, and the old
  one is kept when the new one can't be registered.
- **Start command**, **working directory**, **files directory**: saved
  on the server, used the next time it starts.
- **Running**: where it runs, its status, and Restart.

## Code

| Layer | Files |
| --- | --- |
| core | `app/quick_agent.rs` (settings, terminal, starts, `QuickAgentKeeper`), `quick_agent_messages.rs`, `quick_agent_prompts.rs`, `quick_agent_prompt_files.rs`, `quick_agent_terminals.rs` (Restart) |
| axum | `app/quick_agent*.rs`: `GET`/`PUT /api/quick_agent`, `GET /api/quick_agent/messages`, `POST /api/quick_agent/prompts`, `/prompt_files`, `/terminal` |
| tauri | `app/quick_agent*.rs`, one command each; `quick_picker/` the window and its shortcut |
| svelte | `quick-picker/QuickPickerPage.svelte`, `settings/quick-agent/`, `lib/arc/quick_agent_window.svelte.js`, `lib/arc/components/QuickAgentWindowButton.svelte` |

Its status, messages and prompts are a project agent's code
(`agents_statuses`, `agents_messages`, `agents_prompts`), given an
`Agent` built from the kept terminal (`quick_agent::agent_of`). Every
route takes the bearer token alone, since each runs code on the server.

## Limitations

- A custom command that runs neither `claude` nor `codex` shows no
  status or messages, and a prompt to it is refused: Arc finds no agent
  process to type into.
- Codex starts a new conversation with `/new` in some versions; Clear
  sends `/clear` anyway, as decided.
- The window's page imports the Agents page's components
  (`projects/agents/components/`). They could move to `lib/arc/` if more
  pages share them.

## Testing

`cargo test` covers the settings' checks, the commands typed, a first
start, a resume after the terminal is killed, Restart, prompts and
Clear, the messages, and the prompt files, on a private tmux server with
a fake `claude`; the routes' bearer token; and the shortcut's parsing,
label and file. By hand:

1. `bin/dev` and `cargo tauri dev`, signed in. The Mac app opens; a
   Rex session `Arc` (or tmux `arc-quick-agent`) appears with `claude`.
2. ⌃⌘T in another app: the window opens near the top; the other app
   stays in front. Ask something; the answer arrives while it is open.
3. Escape, then ⌃⌘T again: the same messages. Clear: a new
   conversation.
4. Paste an image: its path in `~/.arc/quick-agent/prompt-images/` goes
   in the prompt.
5. Kill the terminal: within 10 seconds a new one resumes the session.
6. Settings → Quick agent: change the shortcut, choose `codex`, Save,
   Restart: the window shows Codex.
7. The header's icon opens the window; on a small window, Menu has it.
