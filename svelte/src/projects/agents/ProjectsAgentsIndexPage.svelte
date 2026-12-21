<!-- The project's agents, at /projects/:id/agents: each a coding agent
     (claude or codex) running in a terminal in the project's worktree,
     on the server's machine (core/src/app/agents.rs), newest first, with
     its live status (core/src/app/agents_statuses.rs), asked again every
     2 seconds while the page is visible, and New agent. -->
<script>
  import { t } from "ttag";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { pathParams } from "../../lib/router.js";
  import { projectsAgentsNewUrl } from "../../lib/routes.js";
  import { AGENTS_REFRESH_MS, agentsWithStatusesList } from "../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { Badge, Button, ErrorMessage, Icon, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import AgentStatusBadge from "./components/AgentStatusBadge.svelte";

  const projectId = pathParams().id;
  const agents = loaded(() => agentsWithStatusesList(projectId), { table: "app_agents" });

  $effect(() => repeatWhileVisible(agents.reload, AGENTS_REFRESH_MS));
</script>

{#snippet actions()}
  <Button variant="primary" href={projectsAgentsNewUrl(projectId)}>
    <Icon name="hero-plus-micro" class="size-4" />
    {t`New agent`}
  </Button>
{/snippet}

<ProjectsSectionPage title={t`Agents`} {actions}>
  {#snippet children()}
    <ErrorMessage message={agents.error} />
    {#if agents.value?.length}
      <ul class="flex flex-col gap-2">
        {#each agents.value as { agent, status } (agent.id)}
          <li>
            <Panel layout="row" class="items-center justify-between gap-4">
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <Text class="truncate font-medium">{agent.name}</Text>
                  <AgentStatusBadge {status} />
                </div>
                <!-- untranslated: a terminal's session name or id -->
                <Text tone="muted" size="sm" class="truncate font-mono">{agent.terminal_session_id}</Text>
              </div>
              <div class="flex flex-none items-center gap-2">
                <!-- untranslated: program and terminal names -->
                <Badge tone="ghost" class="font-mono">{agent.agent}</Badge>
                <!-- untranslated: a terminal's name -->
                <Badge tone="ghost" class="font-mono">{agent.terminal}</Badge>
                <!-- untranslated: an environment variable -->
                <Badge tone="ghost" class="font-mono">PORT={agent.port}</Badge>
              </div>
            </Panel>
          </li>
        {/each}
      </ul>
    {:else if agents.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No agents yet.`}</Text>
        <Text tone="muted">{t`An agent works in this project's worktree, in a terminal of its own.`}</Text>
      </Panel>
    {/if}
  {/snippet}
</ProjectsSectionPage>
