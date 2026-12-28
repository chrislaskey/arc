<!-- The Quick Agent's window in the desktop app, opened by its shortcut,
     ⌃⌘T unless changed, or the header's link
     (../../../tauri/src/quick_picker/): the Quick Agent's status and
     messages, read from its transcript on the server's machine
     (core/src/app/quick_agent_messages.rs), and below them the prompt
     form, the Agents page's, without its presets. Send types the prompt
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
    quickPickerClose,
    quickPickerOpenApp,
  } from "../lib/core/index.js";
  import { errorMessageOf } from "../lib/error_message.js";
  import { Button, ErrorMessage, Heading, Text } from "../lib/components/index.js";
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

  let transcript = $derived(messages?.transcript ?? null);
  let liveStatus = $derived(messages?.status.status);
  let promptDisabledReason = $derived(
    liveStatus === "stopped"
      ? t`The Quick Agent's terminal is gone. It starts again in a few seconds.`
      : liveStatus === "no_agent"
        ? t`The Quick Agent isn't running in its terminal. Restart it in Settings.`
        : "",
  );

  async function load() {
    try {
      signedIn = Boolean(await currentUserGet());
      if (!signedIn) return;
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
    await sendPrompt(CLEAR_PROMPT);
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
    </header>
    <div class="quick-agent-messages" bind:this={scroller}>
      <ErrorMessage message={loadError} />
      {#if transcript?.messages.length}
        <div class="flex flex-col gap-3">
          {#each transcript.messages as message (message.id)}
            <AgentMessage {message} hasToolResults={transcript.has_tool_results} />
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
