<!-- An agent's page, at /projects/:id/agents/:agent_id: its status bar,
     then its messages, read from its transcript on the server's machine
     (core/src/app/agents_messages.rs), asked again every 2 seconds while
     the page is visible. The prompt form comes next, see
     docs/suggestions/arc-agents.md. -->
<script>
  import { t } from "ttag";
  import { agentsMessagesList } from "../../lib/core/index.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { pathParams } from "../../lib/router.js";
  import { currentAgentLoad } from "../../lib/arc/current_agent.svelte.js";
  import { AGENTS_REFRESH_MS } from "../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { ErrorMessage, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import AgentMessage from "./components/AgentMessage.svelte";
  import AgentStatusBar from "./components/AgentStatusBar.svelte";

  const agentId = pathParams().agent_id;
  const agent = loaded(() => currentAgentLoad(agentId), { table: "app_agents" });
  const messages = loaded(() => agentsMessagesList(agentId), { table: "app_agents" });

  $effect(() => repeatWhileVisible(messages.reload, AGENTS_REFRESH_MS));

  let transcript = $derived(messages.value?.transcript ?? null);
</script>

<ProjectsSectionPage title={agent.value?.name ?? t`Agent`}>
  {#snippet children()}
    <ErrorMessage message={agent.error} />
    {#if agent.value}
      <AgentStatusBar agent={agent.value} status={messages.value?.status ?? null} contextPercent={transcript?.context_usage?.percent_used ?? null} />
    {/if}
    <ErrorMessage message={messages.error} />
    {#if transcript?.messages.length}
      <div class="flex flex-col gap-3">
        {#each transcript.messages as message (message.id)}
          <AgentMessage {message} hasToolResults={transcript.has_tool_results} />
        {/each}
      </div>
    {:else if messages.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No messages yet.`}</Text>
        <Text tone="muted">{t`The agent's messages show here once it writes its transcript, after the first prompt.`}</Text>
      </Panel>
    {/if}
  {/snippet}
</ProjectsSectionPage>
