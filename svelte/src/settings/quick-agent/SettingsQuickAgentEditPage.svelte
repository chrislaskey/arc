<!-- The Quick Agent's settings, at /settings/quick-agent/edit, in the
     Mac app, whose window it is: the shortcut that opens the window, this
     device's (tauri/src/quick_picker/shortcut.rs); the command it starts
     with, its working directory and its files directory, kept on the
     server (core/src/app/quick_agent.rs), used the next time it starts;
     where it runs and its status; and Restart, which ends its terminal
     and starts a new one, as a new session. -->
<script>
  import { t } from "ttag";
  import { quickAgentGet, quickAgentTerminalsCreate, quickAgentUpdate, quickPickerShortcutUpdate } from "../../lib/core/index.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { settingsIndexUrl } from "../../lib/routes.js";
  import { quickAgentWindow, quickAgentWindowLoad } from "../../lib/arc/quick_agent_window.svelte.js";
  import AgentStatusBadge from "../../projects/agents/components/AgentStatusBadge.svelte";
  import { Button, ConfirmDialog, ErrorMessage, Heading, Input, Label, Page, Select, Text } from "../../lib/components/index.js";

  /** @type {import("../../lib/core/http-api.js").QuickAgentSettings} */
  let settings = $state({ command: "claude", custom_command: "", working_directory: "~/.arc", files_directory: "~/.arc/quick-agent" });
  let saving = $state(false);
  let saveError = $state("");
  let saved = $state(false);
  let restarting = $state(false);
  let restartAsked = $state(false);
  let restartError = $state("");

  /** The shortcut pressed in its box, not yet saved, as the plugin reads one. */
  let shortcutPressed = $state("");
  let shortcutPressedLabel = $state("");
  let shortcutError = $state("");
  let shortcutSaved = $state(false);

  $effect(() => quickAgentWindowLoad());

  const quickAgent = loaded(async () => {
    const answer = await quickAgentGet();
    settings = { ...answer.settings };
    return answer;
  });

  let where = $derived.by(() => {
    const terminal = quickAgent.value?.terminal;
    if (!terminal) return t`Not started yet: it starts when its window first opens.`;
    const session = terminal.terminal_session_id;
    return terminal.terminal === "rex" ? t`Runs in the Rex session Arc.` : t`Runs in the tmux session ${session}.`;
  });

  /** @param {SubmitEvent} event */
  async function save(event) {
    event.preventDefault();
    saving = true;
    saveError = "";
    saved = false;
    try {
      const answer = await quickAgentUpdate($state.snapshot(settings));
      settings = { ...answer.settings };
      saved = true;
      await quickAgent.reload();
    } catch (problem) {
      saveError = errorMessageOf(problem);
    } finally {
      saving = false;
    }
  }

  async function restart() {
    restarting = true;
    restartError = "";
    try {
      await quickAgentTerminalsCreate();
      restartAsked = false;
      await quickAgent.reload();
    } catch (problem) {
      restartError = errorMessageOf(problem);
    } finally {
      restarting = false;
    }
  }

  /** The modifier keys, in the order macOS shows them. */
  const MODIFIERS = [
    { key: "ctrlKey", name: "control", symbol: "⌃" },
    { key: "altKey", name: "alt", symbol: "⌥" },
    { key: "shiftKey", name: "shift", symbol: "⇧" },
    { key: "metaKey", name: "super", symbol: "⌘" },
  ];

  /** Takes the keys pressed in the shortcut's box as the new shortcut. @param {KeyboardEvent} event */
  function pressShortcut(event) {
    if (event.key === "Tab") return;
    event.preventDefault();
    if (["Control", "Alt", "Shift", "Meta"].includes(event.key)) return;
    const held = MODIFIERS.filter((modifier) => event[/** @type {"ctrlKey"} */ (modifier.key)]);
    shortcutPressed = [...held.map((modifier) => modifier.name), event.code].join("+");
    const key = event.code.replace(/^Key|^Digit/, "");
    shortcutPressedLabel = held.map((modifier) => modifier.symbol).join("") + key;
    shortcutError = "";
    shortcutSaved = false;
  }

  async function saveShortcut() {
    shortcutError = "";
    try {
      quickAgentWindow.value = await quickPickerShortcutUpdate(shortcutPressed);
      shortcutPressed = "";
      shortcutPressedLabel = "";
      shortcutSaved = true;
    } catch (problem) {
      shortcutError = errorMessageOf(problem);
    }
  }
</script>

<Page>
  <Heading level={1}>{t`Quick agent`}</Heading>
  <Text tone="muted">
    {t`One agent that is always running on the server, for quick questions outside a project. Its window opens with the shortcut, anywhere on the Mac.`}
  </Text>

  {#if quickAgentWindow.value}
    <Heading level={2}>{t`Shortcut`}</Heading>
    <div class="flex max-w-2xl flex-col gap-2">
      <Label text={t`Opens the window, on this Mac`}>
        <Input
          readonly
          class="font-mono"
          value={shortcutPressedLabel || quickAgentWindow.value.label}
          onkeydown={pressShortcut}
          aria-describedby="shortcut-help"
        />
        <Text id="shortcut-help" tone="muted" size="sm">{t`Click the box, then press the new shortcut: ⌃, ⌥ or ⌘ with a key.`}</Text>
      </Label>
      {#if quickAgentWindow.value.error}
        <ErrorMessage message={t`The shortcut is not registered: ${quickAgentWindow.value.error}`} />
      {/if}
      <ErrorMessage message={shortcutError} />
      {#if shortcutSaved}
        <Text tone="muted">{t`Saved.`}</Text>
      {/if}
      <div class="flex justify-end">
        <Button variant="primary" disabled={!shortcutPressed} onclick={saveShortcut}>{t`Save shortcut`}</Button>
      </div>
    </div>
  {/if}

  <Heading level={2}>{t`Agent`}</Heading>
  <ErrorMessage message={quickAgent.error} />
  {#if quickAgent.value}
    <form class="flex max-w-2xl flex-col gap-4" onsubmit={save}>
      <Label text={t`Start command`}>
        <Select bind:value={settings.command}>
          <!-- untranslated: a program's name -->
          <option value="claude">claude</option>
          <!-- untranslated: a program's name -->
          <option value="codex">codex</option>
          <option value="custom">{t`Custom`}</option>
        </Select>
      </Label>
      {#if settings.command === "custom"}
        <Label text={t`Custom command`}>
          <!-- untranslated: a command -->
          <Input bind:value={settings.custom_command} class="font-mono" placeholder="claude --model haiku" spellcheck="false" required />
          <Text tone="muted" size="sm">{t`Typed into the terminal as it is. Status and messages show when it runs claude or codex.`}</Text>
        </Label>
      {/if}
      <Label text={t`Working directory`}>
        <!-- untranslated: a path -->
        <Input bind:value={settings.working_directory} class="font-mono" placeholder="~/.arc" spellcheck="false" />
        <Text tone="muted" size="sm">{t`Where it starts, on the server, created when missing. A full path, starting with / or ~/. Not ~ itself: Claude Code asks again at each start whether to trust the home folder.`}</Text>
      </Label>
      <Label text={t`Files directory`}>
        <!-- untranslated: a path -->
        <Input bind:value={settings.files_directory} class="font-mono" placeholder="~/.arc/quick-agent" spellcheck="false" />
        <Text tone="muted" size="sm">{t`Where pasted images and files are saved, on the server. The agent is told of it.`}</Text>
      </Label>
      <ErrorMessage message={saveError} />
      {#if saved}
        <Text tone="muted">{t`Saved. Restart to start it with these settings.`}</Text>
      {/if}
      <div class="flex justify-end gap-2">
        <Button variant="ghost" href={settingsIndexUrl()}>{t`Back`}</Button>
        <Button variant="primary" type="submit" disabled={saving}>{t`Save`}</Button>
      </div>
    </form>

    <Heading level={2}>{t`Running`}</Heading>
    <div class="flex max-w-2xl items-center justify-between gap-4">
      <div class="flex items-center gap-2">
        {#if quickAgent.value.status}
          <AgentStatusBadge status={quickAgent.value.status} />
        {/if}
        <Text>{where}</Text>
      </div>
      <Button disabled={restarting} onclick={() => (restartAsked = true)}>{t`Restart`}</Button>
    </div>
  {/if}
</Page>

{#if restartAsked}
  <ConfirmDialog
    title={t`Restart the Quick Agent?`}
    confirmLabel={t`Restart`}
    busy={restarting}
    error={restartError}
    onconfirm={restart}
    oncancel={() => (restartAsked = false)}
  >
    <Text>{t`Its terminal ends and a new one starts with the saved settings, as a new session.`}</Text>
  </ConfirmDialog>
{/if}
