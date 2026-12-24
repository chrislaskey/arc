<!-- The switcher beside an agent's name in the breadcrumbs: a menu of the
     project's other agents, then All agents. A double click opens the
     agent opened before this one (../recently_opened.svelte.js). -->
<script>
  import { t } from "ttag";
  import { agentsList } from "../../core/index.js";
  import { loaded } from "../../loaded.svelte.js";
  import { navigateToUrl } from "../../router.js";
  import { projectsAgentsIndexUrl, projectsAgentsShowUrl } from "../../routes.js";
  import { recentlyOpenedPreviousAgentId } from "../recently_opened.svelte.js";
  import ChoiceMenu from "./ChoiceMenu.svelte";

  /** @type {{ projectId: string, agentId: string }} */
  let { projectId, agentId } = $props();

  const agents = loaded(() => agentsList(projectId), { table: "app_agents" });

  let otherAgents = $derived((agents.value ?? []).filter(({ id }) => id !== agentId));
  let previousAgentId = $derived(
    recentlyOpenedPreviousAgentId(
      projectId,
      agentId,
      otherAgents.map(({ id }) => id),
    ),
  );

  function openPreviousAgent() {
    if (previousAgentId) navigateToUrl(projectsAgentsShowUrl(projectId, previousAgentId));
  }
</script>

<ChoiceMenu
  icon="hero-chevron-up-down-micro"
  caret={false}
  title={t`Switch agent`}
  class="btn btn-ghost btn-xs btn-square"
  align="start"
  onopen={agents.reload}
  ondoubleclick={openPreviousAgent}
>
  {#snippet children({ close })}
    {#each otherAgents as agent (agent.id)}
      <li><a href={projectsAgentsShowUrl(projectId, agent.id)} onclick={close}>{agent.name}</a></li>
    {:else}
      <li class="menu-disabled"><span>{agents.loading ? t`Loading…` : t`No other agents`}</span></li>
    {/each}
    <li class="mt-1 border-t border-base-300 pt-1"><a href={projectsAgentsIndexUrl(projectId)} onclick={close}>{t`All agents`}</a></li>
  {/snippet}
</ChoiceMenu>
