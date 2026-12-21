<!-- An agent's status bar, at the top of its page: its live status, the
     agent and its terminal, the terminal's session, how full its context
     window is, and Show in terminal, which brings the terminal to the
     front on the server's machine. Stop comes later, see
     docs/suggestions/arc-agents.md. From Code Reviewer's SessionStatusBar. -->
<script>
  import { t } from "ttag";
  import { agentsTerminalWindowsCreate } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Badge, Button, ErrorMessage, Icon, Panel, Text } from "../../../lib/components/index.js";
  import AgentStatusBadge from "./AgentStatusBadge.svelte";

  /**
   * @type {{
   *   agent: import("../../../lib/core/http-api.js").Agent,
   *   status: import("../../../lib/core/http-api.js").AgentLiveStatus | null,
   *   contextPercent?: number | null,
   * }}
   */
  let { agent, status, contextPercent = null } = $props();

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
    <Button size="sm" disabled={showing || status?.status === "stopped"} onclick={showInTerminal}>
      <Icon name="hero-command-line-micro" class="size-4" />
      {t`Show in terminal`}
    </Button>
  </div>
</Panel>
<ErrorMessage message={error} />
