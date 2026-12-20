<!-- A project's overview, at /projects/:id: its name, repository, branch
     and the branch it started from, status and worktree, then a panel
     each for its Agents, Code and Artifacts, linking to their pages (see
     mockup 8 in docs/suggestions/arc-projects-and-review.md). The
     project's actions, Merge and Close, come here later. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../lib/router.js";
  import { loaded } from "../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../lib/arc/current_project.svelte.js";
  import { projectSections } from "../lib/arc/project_sections.js";
  import { Badge, Button, ErrorMessage, Heading, Icon, Panel, Text } from "../lib/components/index.js";
  import PageHeader from "../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../lib/arc/components/PageWithBackground.svelte";
  import { folderNameOf } from "../lib/arc/paths.js";

  const id = pathParams().id;
  const project = loaded(() => currentProjectLoad(id), { table: "app_projects" });

  let sections = $derived(Object.fromEntries(projectSections(id).map((section) => [section.id, section])));

  /** @param {string} status */
  function statusLabel(status) {
    return status === "active" ? t`Active` : status;
  }

</script>

<PageWithBackground>
  {#if project.needsConnection}
    <Text tone="muted">{t`Projects need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={project.error} />
  {#if project.value}
    {@const shown = project.value}
    <PageHeader>
      {shown.name}
      {#snippet description()}
        <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <!-- untranslated: a repository, branch names and a path -->
          <span class="inline-flex items-center gap-1 font-mono text-sm">
            <Icon name="hero-arrows-right-left-micro" class="size-4" />
            {folderNameOf(shown.repository_path)} · {shown.branch} → {shown.base_branch}
          </span>
          <Badge tone="primary">{statusLabel(shown.status)}</Badge>
          <span class="font-mono text-sm text-base-content/60">{shown.worktree_path}</span>
        </span>
      {/snippet}
    </PageHeader>

    <div class="grid gap-4 lg:grid-cols-3">
      <Panel as="section">
        <div class="flex items-center gap-2">
          <Icon name={sections.agents.icon} class="size-5" />
          <Heading class="grow">{sections.agents.label}</Heading>
        </div>
        <Text tone="muted">{t`No agents yet.`}</Text>
        <Button size="sm" class="self-start" href={sections.agents.href}>{t`All agents`}</Button>
      </Panel>
      <Panel as="section">
        <div class="flex items-center gap-2">
          <Icon name={sections.code.icon} class="size-5" />
          <Heading class="grow">{sections.code.label}</Heading>
        </div>
        <Text tone="muted">{t`No changes yet.`}</Text>
        <Button size="sm" class="self-start" href={sections.code.href}>{t`Open diff`}</Button>
      </Panel>
      <Panel as="section">
        <div class="flex items-center gap-2">
          <Icon name={sections.artifacts.icon} class="size-5" />
          <Heading class="grow">{sections.artifacts.label}</Heading>
        </div>
        <Text tone="muted">{t`No artifacts yet.`}</Text>
        <Button size="sm" class="self-start" href={sections.artifacts.href}>{t`All artifacts`}</Button>
      </Panel>
    </div>
  {/if}
</PageWithBackground>
