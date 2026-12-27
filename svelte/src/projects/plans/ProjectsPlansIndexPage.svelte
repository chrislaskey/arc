<!-- The project's plans, at /projects/:id/plans: each folder of plans/ in
     its artifacts directory with a plan.md, the last changed first, with
     its title, how many of its lines are open, and when it last changed.
     A row opens the plan, and New plan starts one. See
     docs/suggestions/arc-plans.md. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { projectsPlansNewUrl, projectsPlansShowUrl, projectsShowUrl } from "../../lib/routes.js";
  import { plansList } from "../../lib/core/index.js";
  import { Button, ErrorMessage, Icon, Panel, Text } from "../../lib/components/index.js";
  import { timeAgo } from "../agents/components/messages_formats.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";

  const id = pathParams().id;
  const plans = loaded(() => plansList(id), { table: "app_projects" });
</script>

<ProjectsSectionPage
  title={t`Plans`}
  backHref={projectsShowUrl(id)}
  description={t`The plans agents write with you, each a folder of Markdown in the project's artifacts directory.`}
>
  {#snippet actions()}
    <Button size="sm" variant="ghost" onclick={plans.reload}>
      <Icon name="hero-arrow-path-micro" class="size-4" />
      {t`Reload`}
    </Button>
    <Button variant="primary" href={projectsPlansNewUrl(id)}>
      <Icon name="hero-plus-micro" class="size-4" />
      {t`New plan`}
    </Button>
  {/snippet}
  {#snippet children()}
    <ErrorMessage message={plans.error} />
    {#if plans.value?.plans.length}
      <ul class="flex flex-col overflow-hidden rounded-xl border border-base-300 bg-base-100 shadow-sm">
        {#each plans.value.plans as plan (plan.slug)}
          {@const count = plan.open_count}
          <li class="border-b border-base-content/10 last:border-b-0">
            <a href={projectsPlansShowUrl(id, plan.slug)} class="flex items-center gap-4 px-4 py-3 text-inherit no-underline hover:bg-base-content/5">
              <span class="min-w-0 flex-1">
                <!-- untranslated: a plan's title, from its file -->
                <Text class="truncate font-semibold">{plan.title}</Text>
                <!-- untranslated: a folder -->
                <Text tone="muted" size="sm" class="truncate font-mono text-xs">plans/{plan.slug}/</Text>
              </span>
              <Text as="span" size="sm" class="flex-none">
                {count ? ngettext(msgid`${count} open`, `${count} open`, count) : t`Nothing open`}
              </Text>
              <Text as="span" tone="muted" size="sm" class="w-28 flex-none text-right">{timeAgo(Date.parse(plan.modified_at))}</Text>
            </a>
          </li>
        {/each}
      </ul>
    {:else if plans.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No plans yet.`}</Text>
        <Text tone="muted">{t`A plan is a folder with a plan.md, in:`}</Text>
        <!-- untranslated: a path -->
        <Text tone="muted" size="sm" class="font-mono">{plans.value.directory}</Text>
      </Panel>
    {/if}
  {/snippet}
</ProjectsSectionPage>
