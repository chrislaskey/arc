<!-- A plan, at /projects/:id/plans/:plan: its plan.md as a document,
     line by line, with a line's → opening its file's page, Ask on each
     line and the plan's reviews (components/PlanDocument.svelte), and on
     the right the Reviews panel, then the Open panel, the lines not
     agreed yet. Reload reads the files again, after an agent or an
     editor changed them; Open in vim opens plan.md in a Rex window. See docs/suggestions/arc-plans.md. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../../lib/arc/current_project.svelte.js";
  import { projectsPlansIndexUrl } from "../../lib/routes.js";
  import { plansGet } from "../../lib/core/index.js";
  import { Button, ErrorMessage, Icon, Text } from "../../lib/components/index.js";
  import PageHeader from "../../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../../lib/arc/components/PageWithBackground.svelte";
  import PlanDocument from "./components/PlanDocument.svelte";
  import PlansEditorButton from "./components/PlansEditorButton.svelte";
  import { PLAN_FILE } from "./components/plans.js";

  const id = pathParams().id;
  const slug = pathParams().plan;
  loaded(() => currentProjectLoad(id), { table: "app_projects" });
  const plan = loaded(() => plansGet(id, slug), { table: "app_projects" });

  let editorError = $state("");
</script>

<PageWithBackground class="max-w-[1120px]!">
  <PageHeader backHref={projectsPlansIndexUrl(id)}>
    <!-- untranslated: the plan's title, from its file -->
    {plan.value?.title ?? slug}
    {#snippet description()}
      <!-- untranslated: a path -->
      <span class="font-mono text-sm">plans/{slug}/plan.md</span>
    {/snippet}
    {#snippet actions()}
      <Button size="sm" variant="ghost" onclick={plan.reload}>
        <Icon name="hero-arrow-path-micro" class="size-4" />
        {t`Reload`}
      </Button>
      <PlansEditorButton projectId={id} plan={slug} path={PLAN_FILE} onerror={(message) => (editorError = message)} />
    {/snippet}
  </PageHeader>
  {#if plan.needsConnection}
    <Text tone="muted">{t`Plans need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={plan.error} />
  <ErrorMessage message={editorError} />
  {#if plan.value}
    <PlanDocument projectId={id} plan={slug} path={PLAN_FILE} lines={plan.value.file.lines} openSections={plan.value.open} />
  {/if}
</PageWithBackground>
