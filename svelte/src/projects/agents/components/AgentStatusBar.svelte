<!-- An agent's status bar, at the top of its page: its live status, the
     agent and its terminal, the terminal's session, how full its context
     window is, Show in terminal, which brings the terminal to the front
     on the server's machine, or, once its terminal is gone, Continue,
     which starts a new one resuming the agent's session and calls
     `oncontinued`, and Stop, which ends the terminal and deletes the
     agent once confirmed, then calls `onstopped`. From Code Reviewer's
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
   *   onstopped: () => void,
   *   oncontinued: () => void,
   * }}
   */
  let { agent, status, contextPercent = null, onstopped, oncontinued } = $props();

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

<Panel layout="row" class="flex-wrap items-center gap-2">
  <AgentStatusBadge {status} />
  <!-- untranslated: program and terminal names -->
  <Badge tone="ghost" class="font-mono">{agent.agent}</Badge>
  <!-- untranslated: a terminal's name -->
  <Badge tone="ghost" class="font-mono">{agent.terminal}</Badge>
  <!-- untranslated: an environment variable -->
  <Badge tone="ghost" class="font-mono">PORT={agent.port}</Badge>
  <!-- untranslated: a terminal's session name or id -->
  <Text tone="muted" size="sm" class="min-w-0 truncate font-mono">{agent.terminal_session_id}</Text>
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
