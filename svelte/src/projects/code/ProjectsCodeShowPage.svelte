<!-- The project's code, at /projects/:id/code: its branch's diff. A
     landing page for now. -->
<script>
  import { t } from "ttag";
  import { Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
</script>

<ProjectsSectionPage title={t`Code`}>
  {#snippet children(project)}
    {@const baseBranch = project.base_branch}
    <Panel class="items-center py-10 text-center">
      <Text>{t`The diff isn't built yet.`}</Text>
      <Text tone="muted">{t`It will show this branch's changes against ${baseBranch}.`}</Text>
    </Panel>
  {/snippet}
</ProjectsSectionPage>
