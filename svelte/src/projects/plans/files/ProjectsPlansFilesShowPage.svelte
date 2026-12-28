<!-- A file of a plan, at /projects/:id/plans/:plan/files/<path>: the file
     a line's → or a link opens, shown just as plan.md is, with Ask on
     each line and the Reviews panel (../components/PlanDocument.svelte),
     but no Open panel; with a link back to plan.md, Reload, and Open in
     vim. See
     docs/suggestions/arc-plans.md. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../../../lib/router.js";
  import { loaded } from "../../../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../../../lib/arc/current_project.svelte.js";
  import { projectsPlansShowUrl } from "../../../lib/routes.js";
  import { plansFilesGet } from "../../../lib/core/index.js";
  import { Button, ErrorMessage, Icon, Text } from "../../../lib/components/index.js";
  import PageHeader from "../../../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../../../lib/arc/components/PageWithBackground.svelte";
  import PlanDocument from "../components/PlanDocument.svelte";
  import PlansEditorButton from "../components/PlansEditorButton.svelte";

  const id = pathParams().id;
  const slug = pathParams().plan;
  const path = pathParams().path;
  loaded(() => currentProjectLoad(id), { table: "app_projects" });
  const file = loaded(() => plansFilesGet(id, slug, path), { table: "app_projects" });

  let editorError = $state("");
</script>

<PageWithBackground class="max-w-[1120px]!">
  <PageHeader backHref={projectsPlansShowUrl(id, slug)}>
    <!-- untranslated: the file's title, or its path -->
    {file.value?.title ?? path}
    {#snippet description()}
      <!-- untranslated: a path -->
      <span class="font-mono text-sm">plans/{slug}/{path}</span>
    {/snippet}
    {#snippet actions()}
      <Button size="sm" variant="ghost" onclick={file.reload}>
        <Icon name="hero-arrow-path-micro" class="size-4" />
        {t`Reload`}
      </Button>
      <PlansEditorButton projectId={id} plan={slug} {path} onerror={(message) => (editorError = message)} />
    {/snippet}
  </PageHeader>
  {#if file.needsConnection}
    <Text tone="muted">{t`Plans need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={file.error} />
  <ErrorMessage message={editorError} />
  {#if file.value}
    {#if file.value.lines.length}
      <PlanDocument projectId={id} plan={slug} {path} lines={file.value.lines} />
    {:else}
      <Text tone="muted">{t`This file is empty.`}</Text>
    {/if}
  {/if}
</PageWithBackground>
