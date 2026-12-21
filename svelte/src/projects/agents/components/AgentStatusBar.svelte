<!-- An agent's status bar, at the top of its page: its live status, the
     agent and its terminal, the terminal's session, and how full its
     context window is. Show in terminal and Stop come later, see
     docs/suggestions/arc-agents.md. From Code Reviewer's SessionStatusBar. -->
<script>
  import { t } from "ttag";
  import { Badge, Panel, Text } from "../../../lib/components/index.js";
  import AgentStatusBadge from "./AgentStatusBadge.svelte";

  /**
   * @type {{
   *   agent: import("../../../lib/core/http-api.js").Agent,
   *   status: import("../../../lib/core/http-api.js").AgentLiveStatus | null,
   *   contextPercent?: number | null,
   * }}
   */
  let { agent, status, contextPercent = null } = $props();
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
  {#if contextPercent !== null}
    <Text tone="muted" size="sm" class="ml-auto">{t`Context ${contextPercent}% full`}</Text>
  {/if}
</Panel>
