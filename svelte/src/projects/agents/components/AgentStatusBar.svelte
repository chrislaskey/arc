<!-- An agent's status bar, at the top of its page: its live status, the
     agent and the model it uses now, when its transcript says, its terminal, how full its context
     window is, Show in terminal, which brings the terminal to the front
     on the server's machine, or, once its terminal is gone, Continue,
     which starts a new one resuming the agent's session and calls
     `oncontinued`, and Stop, which ends the terminal and deletes the
     agent once confirmed, then calls `onstopped`. While the agent is busy,
     its edge glows in moving colours. From Code Reviewer's
     SessionStatusBar. -->
<script>
  import { t } from "ttag";
  import { agentsDelete, agentsTerminalsCreate, agentsTerminalWindowsCreate } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Badge, Button, ConfirmDialog, ErrorMessage, Icon, Panel, Text } from "../../../lib/components/index.js";
  import AgentStatusBadge from "./AgentStatusBadge.svelte";

  /**
   * @type {{
   *   agent: import("../../../lib/core/http-api.js").Agent,
   *   status: import("../../../lib/core/http-api.js").AgentLiveStatus | null,
   *   contextPercent?: number | null,
   *   model?: string | null,
   *   onstopped: () => void,
   *   oncontinued: () => void,
   * }}
   */
  let { agent, status, contextPercent = null, model = null, onstopped, oncontinued } = $props();

  let continuing = $state(false);

  async function continueAgent() {
    continuing = true;
    error = "";
    try {
      await agentsTerminalsCreate(agent.id);
      oncontinued();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      continuing = false;
    }
  }

  let stopping = $state(false);
  let stopBusy = $state(false);
  let stopError = $state("");

  async function stop() {
    stopBusy = true;
    stopError = "";
    try {
      await agentsDelete(agent.id);
      stopping = false;
      onstopped();
    } catch (problem) {
      stopError = errorMessageOf(problem);
    } finally {
      stopBusy = false;
    }
  }

  let showing = $state(false);
  let error = $state("");

  async function showInTerminal() {
    showing = true;
    error = "";
    try {
      await agentsTerminalWindowsCreate(agent.id);
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      showing = false;
    }
  }
</script>

<Panel layout="row" class={["flex-wrap items-center gap-2", status?.status === "busy" && "agent-busy"]}>
  <AgentStatusBadge {status} />
  <!-- untranslated: program and terminal names -->
  <Badge tone="ghost" class="font-mono">{agent.agent}</Badge>
  {#if model}
    <!-- untranslated: a model's id or name -->
    <Badge tone="ghost" class="font-mono">{model}</Badge>
  {/if}
  <!-- untranslated: a terminal's name -->
  <Badge tone="ghost" class="font-mono">{agent.terminal}</Badge>
  <!-- untranslated: an environment variable -->
  <Badge tone="ghost" class="font-mono">PORT={agent.port}</Badge>
  <div class="ml-auto flex items-center gap-2">
    {#if contextPercent !== null}
      <Text tone="muted" size="sm">{t`Context ${contextPercent}% full`}</Text>
    {/if}
    {#if status?.status === "stopped"}
      <Button size="sm" variant="primary" disabled={continuing} onclick={continueAgent}>
        <Icon name="hero-play-micro" class="size-4" />
        {continuing ? t`Continuing…` : t`Continue`}
      </Button>
    {:else}
      <Button size="sm" disabled={showing} onclick={showInTerminal}>
        <Icon name="hero-command-line-micro" class="size-4" />
        {t`Show in terminal`}
      </Button>
    {/if}
    <Button size="sm" variant="danger" onclick={() => (stopping = true)}>
      <Icon name="hero-stop-micro" class="size-4" />
      {t`Stop`}
    </Button>
  </div>
</Panel>
<ErrorMessage message={error} />
{#if stopping}
  {@const name = agent.name}
  <ConfirmDialog
    title={t`Stop ${name}?`}
    confirmLabel={t`Stop agent`}
    cancelLabel={t`Keep running`}
    variant="danger"
    busy={stopBusy}
    error={stopError}
    onconfirm={stop}
    oncancel={() => (stopping = false)}
  >
    <Text>{t`Its terminal is ended, with the agent in it, and it leaves the project's agents. Its transcript stays where the agent wrote it.`}</Text>
  </ConfirmDialog>
{/if}

<style>
  /* The glow is a box-shadow: WebKit leaves blurred layers behind as
     boxes. z-index 1 keeps the messages below from covering it; ::before
     draws the panel and its rainbow edge. From Code Reviewer. */
  :global(.panel.agent-busy) {
    position: relative;
    z-index: 1;
    border-color: transparent;
    background: transparent;
    animation: agent-busy-glow 8s linear infinite;
  }

  :global(.panel.agent-busy)::before {
    content: "";
    position: absolute;
    inset: -1px;
    z-index: -1;
    border: 1px solid transparent;
    border-radius: 10px;
    background:
      linear-gradient(var(--card), var(--card)) padding-box,
      linear-gradient(90deg, #ff2bd6, #ff4f9a, #c04bff, #7b5cff, #3d8bff, #7b5cff, #c04bff, #ff4f9a, #ff2bd6) border-box;
    background-size:
      100% 100%,
      300% 100%;
    animation: agent-busy-edge 20s linear infinite;
  }

  /* One whole repeat, so the loop has no seam. */
  @keyframes agent-busy-edge {
    from {
      background-position: 0 0;
    }
    to {
      background-position: 150% 0;
    }
  }

  @keyframes agent-busy-glow {
    0%,
    100% {
      box-shadow:
        -6px 0 16px -4px rgb(255 43 214 / 0.4),
        0 -4px 16px -6px rgb(192 75 255 / 0.4),
        6px 0 16px -4px rgb(61 139 255 / 0.4),
        0 4px 16px -6px rgb(255 79 154 / 0.4);
    }
    25% {
      box-shadow:
        -6px 0 16px -4px rgb(255 79 154 / 0.4),
        0 -4px 16px -6px rgb(255 43 214 / 0.4),
        6px 0 16px -4px rgb(192 75 255 / 0.4),
        0 4px 16px -6px rgb(61 139 255 / 0.4);
    }
    50% {
      box-shadow:
        -6px 0 16px -4px rgb(61 139 255 / 0.4),
        0 -4px 16px -6px rgb(255 79 154 / 0.4),
        6px 0 16px -4px rgb(255 43 214 / 0.4),
        0 4px 16px -6px rgb(192 75 255 / 0.4);
    }
    75% {
      box-shadow:
        -6px 0 16px -4px rgb(192 75 255 / 0.4),
        0 -4px 16px -6px rgb(61 139 255 / 0.4),
        6px 0 16px -4px rgb(255 79 154 / 0.4),
        0 4px 16px -6px rgb(255 43 214 / 0.4);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    :global(.panel.agent-busy),
    :global(.panel.agent-busy)::before {
      animation: none;
    }

    :global(.panel.agent-busy) {
      box-shadow:
        -6px 0 16px -4px rgb(255 43 214 / 0.4),
        6px 0 16px -4px rgb(61 139 255 / 0.4);
    }
  }
</style>
