<!-- The project's artifacts, at /projects/:id/artifacts: the files in its
     artifacts directory. A landing page for now. -->
<script>
  import { t } from "ttag";
  import { Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
</script>

<ProjectsSectionPage title={t`Artifacts`}>
  {#snippet children(project)}
    <Panel class="items-center py-10 text-center">
      <Text>{t`No artifacts yet.`}</Text>
      <Text tone="muted">{t`Plans, screenshots and pages the agents make go in:`}</Text>
      <!-- untranslated: a path -->
      <Text tone="muted" size="sm" class="font-mono">{project.artifacts_directory}</Text>
    </Panel>
  {/snippet}
</ProjectsSectionPage>
