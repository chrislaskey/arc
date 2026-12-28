<!-- The Quick Agent's window in the desktop app, opened by its shortcut,
     ⌃⌘T unless changed, or the header's link
     (../../../tauri/src/quick_picker/): the Quick Agent's status, its
     model and messages, read from its transcript on the server's machine
     (core/src/app/quick_agent_messages.rs), and below them the prompt
     form, the Agents page's, without its presets. Clear hides the messages
     shown, until the server reads the new conversation. Show terminal brings
     its terminal to the front, as when it waits for an answer there,
     which the window suggests while it reports no status, and Open Arc
     brings the app's window forward. The theme is the signed-in person's,
     taken again at each load. Send types the prompt
     into the agent's terminal and keeps the window open; Clear sends
     /clear, which starts a new conversation. Files pasted, dropped or
     attached are saved in its files directory on the server. The
     messages are asked for when the page loads, which starts the agent
     on the server the first time, at each opening, and every 2 seconds
     while the window is open. Escape or a click elsewhere closes it.
     With nobody signed in, it says so and opens the app. -->
<script>
  import { t } from "ttag";
  import { tick } from "svelte";
  import {
    currentUserGet,
    onQuickPickerOpened,
    quickAgentMessagesList,
    quickAgentPromptFilesCreate,
    quickAgentPromptsCreate,
    quickAgentTerminalWindowsCreate,
    quickPickerClose,
    quickPickerOpenApp,
  } from "../lib/core/index.js";
  import { errorMessageOf } from "../lib/error_message.js";
  import { currentTheme, themesFollow } from "../lib/layouts/themes.js";
  import { Badge, Button, ErrorMessage, Heading, Link, Text } from "../lib/components/index.js";
  import AgentMessage from "../projects/agents/components/AgentMessage.svelte";
  import AgentStatusBadge from "../projects/agents/components/AgentStatusBadge.svelte";
  import PromptForm from "../projects/agents/components/PromptForm.svelte";
  import { readFileAsBase64 } from "../projects/agents/components/prompt_files.js";

  /** How often the messages are asked for while the window is open. */
  const REFRESH_MS = 2000;
  /** The key the unsent prompt is kept under on this device. */
  const DRAFT_KEY = "quick-agent";
  /** What Clear sends: the agent starts a new conversation. */
  const CLEAR_PROMPT = "/clear";

  let signedIn = $state(true);
  let isOpen = $state(false);
  /** @type {import("../lib/core/http-api.js").AgentMessages | null} */
  let messages = $state(null);
  let loadError = $state("");
  let sendError = $state("");
  let clearing = $state(false);
  /** @type {HTMLDivElement | undefined} */
  let scroller = $state();
  /** @type {HTMLDivElement | undefined} */
  let promptArea = $state();
  /** @type {HTMLDivElement | undefined} */
  let signedOutArea = $state();

  /** The ids of the messages shown when Clear was sent, hidden from then on. */
  let clearedMessageIds = $state(new Set());

  let transcript = $derived(messages?.transcript ?? null);
  let shownMessages = $derived((transcript?.messages ?? []).filter((message) => !clearedMessageIds.has(message.id)));
  let liveStatus = $derived(messages?.status.status);
  /** Claude Code reports no status while a question in its terminal waits. */
  let mayBeWaiting = $derived(liveStatus === "running" || liveStatus === "no_agent");
  let promptDisabledReason = $derived(
    liveStatus === "stopped"
      ? t`The Quick Agent's terminal is gone. It starts again in a few seconds.`
      : liveStatus === "no_agent"
        ? t`The Quick Agent isn't running in its terminal. Restart it in Settings.`
        : "",
  );

  async function load() {
    try {
      const user = await currentUserGet();
      signedIn = Boolean(user);
      if (!user) return;
      const theme = user.preferences?.theme ?? "system";
      if (theme !== currentTheme()) themesFollow(theme);
      const wasAtBottom = atBottom();
      const before = messages?.transcript?.messages.length ?? 0;
      messages = await quickAgentMessagesList();
      loadError = "";
      if (wasAtBottom || (messages.transcript?.messages.length ?? 0) > before) scrollToBottom();
    } catch (problem) {
      loadError = errorMessageOf(problem);
    }
  }

  function atBottom() {
    if (!scroller) return true;
    return scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 40;
  }

  async function scrollToBottom() {
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight });
  }

  async function opened() {
    isOpen = true;
    await load();
    await scrollToBottom();
    await tick();
    (signedIn ? promptArea?.querySelector("textarea") : signedOutArea?.querySelector("button"))?.focus();
  }

  /** @param {string} prompt */
  async function sendPrompt(prompt) {
    sendError = "";
    try {
      await quickAgentPromptsCreate({ prompt });
    } catch (problem) {
      sendError = errorMessageOf(problem);
      return false;
    }
    await load();
    scrollToBottom();
    return true;
  }

  async function clear() {
    clearing = true;
    const shownIds = shownMessages.map((message) => message.id);
    if (await sendPrompt(CLEAR_PROMPT)) clearedMessageIds = new Set([...clearedMessageIds, ...shownIds]);
    clearing = false;
  }

  /** @param {File} file */
  async function attachFile(file) {
    const saved = await quickAgentPromptFilesCreate({
      media_type: file.type,
      data_base64: await readFileAsBase64(file),
      file_name: file.name,
    });
    return saved.path;
  }

  async function showTerminal() {
    try {
      await quickAgentTerminalWindowsCreate();
      loadError = "";
    } catch (problem) {
      loadError = errorMessageOf(problem);
    }
  }

  async function openApp() {
    try {
      await quickPickerOpenApp();
    } catch (problem) {
      loadError = errorMessageOf(problem);
    }
  }

  /** @param {KeyboardEvent} event */
  function onKeydown(event) {
    if (event.key === "Escape") {
      event.preventDefault();
      quickPickerClose();
    }
  }

  $effect(() => onQuickPickerOpened(opened));
  $effect(() => {
    const interval = setInterval(() => {
      if (isOpen) load();
    }, REFRESH_MS);
    return () => clearInterval(interval);
  });
  // Loaded once at startup, hidden: the server starts the agent then.
  load();
</script>

<svelte:window onkeydown={onKeydown} onblur={() => (isOpen = false)} />

{#if signedIn}
  <div class="quick-agent">
    <header class="flex items-center gap-2">
      <Heading level={1} class="text-base">{t`Quick agent`}</Heading>
      <AgentStatusBadge status={messages?.status ?? null} />
      {#if transcript?.model}
        <!-- untranslated: a model's id or name -->
        <Badge tone="ghost" class="font-mono">{transcript.model}</Badge>
      {/if}
      <Button variant="ghost" size="sm" class="ml-auto" title={t`Brings its terminal to the front, as when it asks something there`} onclick={showTerminal}>
        {t`Show terminal`}
      </Button>
      <Button variant="ghost" size="sm" title={t`Brings the Arc window to the front`} onclick={openApp}>
        {t`Open Arc`}
      </Button>
    </header>
    {#if mayBeWaiting}
      <Text tone="muted" size="sm">
        {t`The Quick Agent isn't reporting a status. It may be waiting for an answer in its terminal, as when Claude Code asks whether to trust a folder.`}
        <Link size="sm" onclick={showTerminal}>{t`Show terminal`}</Link>
      </Text>
    {/if}
    <div class="quick-agent-messages" bind:this={scroller}>
      <ErrorMessage message={loadError} />
      {#if shownMessages.length}
        <div class="flex flex-col gap-3">
          {#each shownMessages as message (message.id)}
            <AgentMessage {message} hasToolResults={transcript?.has_tool_results ?? false} />
          {/each}
        </div>
      {:else if messages}
        <div class="flex h-full flex-col items-center justify-center gap-1 text-center">
          <Text>{t`No messages yet.`}</Text>
          <Text tone="muted" size="sm">{t`Ask anything. The Quick Agent keeps running when this window closes.`}</Text>
        </div>
      {/if}
    </div>
    <div bind:this={promptArea}>
      <ErrorMessage message={sendError} />
      <PromptForm
        agentId={DRAFT_KEY}
        presets={false}
        disabled={promptDisabledReason !== ""}
        disabledReason={promptDisabledReason}
        onSend={sendPrompt}
        onAttachFile={attachFile}
      >
        {#snippet controls()}
          <Button
            variant="ghost"
            size="sm"
            title={t`Sends /clear: the agent starts a new conversation.`}
            disabled={clearing || promptDisabledReason !== ""}
            onclick={clear}
          >
            {clearing ? t`Clearing…` : t`Clear`}
          </Button>
        {/snippet}
      </PromptForm>
    </div>
  </div>
{:else}
  <div class="quick-agent">
    <div class="quick-agent-signed-out" bind:this={signedOutArea}>
      <Text>{t`Log in to Arc to ask the Quick Agent.`}</Text>
      <Button variant="primary" size="sm" onclick={openApp}>{t`Open Arc`}</Button>
      <ErrorMessage message={loadError} />
    </div>
  </div>
{/if}
