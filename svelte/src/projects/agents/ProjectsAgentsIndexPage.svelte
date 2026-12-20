<!-- The project's agents, at /projects/:id/agents: each a coding agent
     (claude or codex) running in a terminal in the project's worktree.
     A landing page for now; the list, an agent's page and New agent come
     next, modeled on Code Reviewer's sessions. -->
<script>
  import { t } from "ttag";
  import { Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
</script>

<ProjectsSectionPage title={t`Agents`}>
  {#snippet children()}
    <Panel class="items-center py-10 text-center">
      <Text>{t`No agents yet.`}</Text>
      <Text tone="muted">{t`An agent works in this project's worktree, in a terminal of its own.`}</Text>
    </Panel>
  {/snippet}
</ProjectsSectionPage>
