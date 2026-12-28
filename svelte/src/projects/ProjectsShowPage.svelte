<!-- A project's overview, at /projects/:id: its name and a sentence
     about the page, then a Details panel with its repository, branch and
     the branch it started from, status and worktree, then a panel each
     for its Plans, Agents, Code and Artifacts, linking to their pages
     (see mockup 8 in docs/suggestions/arc-projects-and-review.md). The
     Plans panel lists the last changed plans with their open counts, and
     New opens the New plan page, asked again as artifacts are. The Agents
     panel lists the agents with their live status, asked again every 2
     seconds while the page is visible, and New opens the New agent
     page. The Artifacts panel lists the newest files, asked again every
     few seconds. Beside the title, the Actions menu: the Code page's Git
     menu, read from the worktree's git status
     (core/src/app/projects_git_statuses.rs), or Close in Arc only when
     the worktree's folder is gone. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { pathParams } from "../lib/router.js";
  import { loaded } from "../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../lib/arc/current_project.svelte.js";
  import { projectSections } from "../lib/arc/project_sections.js";
  import { Alert, Badge, Button, ErrorMessage, Heading, Icon, Panel, Text } from "../lib/components/index.js";
  import GitMenu from "./code/components/GitMenu.svelte";
  import PageHeader from "../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../lib/arc/components/PageWithBackground.svelte";
  import { folderNameOf } from "../lib/arc/paths.js";
  import { projectStatusLabel } from "../lib/arc/project_statuses.js";
  import {
    homeUrl,
    projectsAgentsNewUrl,
    projectsAgentsShowUrl,
    projectsArtifactsShowUrl,
    projectsPlansNewUrl,
    projectsPlansShowUrl,
  } from "../lib/routes.js";
  import { artifactsList, plansList, projectsGitStatusesGet } from "../lib/core/index.js";
  import { AGENTS_REFRESH_MS, agentsWithStatusesList } from "../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../lib/arc/repeat_while_visible.js";
  import AgentStatusBadge from "./agents/components/AgentStatusBadge.svelte";
  import { timeAgo } from "./agents/components/messages_formats.js";
  import { ARTIFACTS_REFRESH_MS, artifactIcon, artifactName } from "./artifacts/components/artifacts.js";

  /** How many of the newest artifacts the panel lists. */
  const ARTIFACTS_SHOWN = 5;
  /** How many of the last changed plans the panel lists. */
  const PLANS_SHOWN = 5;

  const id = pathParams().id;
  const project = loaded(() => currentProjectLoad(id), { table: "app_projects" });
  const agents = loaded(() => agentsWithStatusesList(id), { table: "app_agents" });

  const artifacts = loaded(() => artifactsList(id), { table: "app_projects" });
  const plans = loaded(() => plansList(id), { table: "app_projects" });
  const gitStatus = loaded(() => projectsGitStatusesGet(id), { table: "app_projects" });

  /** What the last commit or rebase did. */
  let actionMessage = $state("");

  $effect(() => repeatWhileVisible(agents.reload, AGENTS_REFRESH_MS));
  $effect(() => repeatWhileVisible(artifacts.reload, ARTIFACTS_REFRESH_MS));
  $effect(() => repeatWhileVisible(plans.reload, ARTIFACTS_REFRESH_MS));

  let sections = $derived(Object.fromEntries(projectSections(id).map((section) => [section.id, section])));

  /** @param {string} message */
  async function actionChanged(message) {
    actionMessage = message;
    await gitStatus.reload();
  }

  async function actionFinished() {
    actionMessage = "";
    await Promise.all([project.reload(), gitStatus.reload(), agents.reload()]);
  }

</script>

<PageWithBackground>
  {#if project.needsConnection}
    <Text tone="muted">{t`Projects need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={project.error} />
  {#if project.value}
    {@const shown = project.value}
    <PageHeader backHref={homeUrl()}>
      {shown.name}
      {#snippet description()}
        {t`One feature on a branch of its own: its plans, agents, code and artifacts.`}
      {/snippet}
      {#snippet actions()}
        {#if shown.status === "active" && gitStatus.value}
          <GitMenu
            projectId={id}
            label={t`Actions`}
            git={gitStatus.value.git}
            missingWorktree={gitStatus.value.worktree_missing ? { name: shown.name, path: shown.worktree_path } : null}
            baseBranch={shown.base_branch}
            onchanged={actionChanged}
            onfinished={actionFinished}
          />
        {/if}
      {/snippet}
    </PageHeader>
    <ErrorMessage message={gitStatus.error} />
    {#if actionMessage}
      <Alert tone="success" class="mb-3">{actionMessage}</Alert>
    {/if}

    <Panel as="section" class="mb-4">
      <Heading>{t`Details`}</Heading>
      <dl class="grid grid-cols-[max-content_minmax(0,1fr)] items-baseline gap-x-6 gap-y-2">
        <dt><Text tone="muted" size="sm">{t`Status`}</Text></dt>
        <dd><Badge>{projectStatusLabel(shown.status)}</Badge></dd>
        <dt><Text tone="muted" size="sm">{t`Repository`}</Text></dt>
        <!-- untranslated: a repository, branch names and a path -->
        <dd><Text size="sm" class="truncate font-mono" title={shown.repository_path}>{folderNameOf(shown.repository_path)}</Text></dd>
        <dt><Text tone="muted" size="sm">{t`Branch`}</Text></dt>
        <dd>
          <Text size="sm" class="inline-flex items-center gap-1 font-mono">
            {shown.branch}
            <Icon name="hero-arrow-right-micro" class="size-4 flex-none text-base-content/50" />
            {shown.base_branch}
          </Text>
        </dd>
        <dt><Text tone="muted" size="sm">{t`Worktree`}</Text></dt>
        <dd><Text size="sm" class="truncate font-mono" title={shown.worktree_path}>{shown.worktree_path}</Text></dd>
      </dl>
    </Panel>

    <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      <Panel as="section">
        <div class="flex items-center gap-2">
          <Icon name={sections.plans.icon} class="size-5" />
          <Heading class="grow">{sections.plans.label}</Heading>
          <Button size="sm" href={projectsPlansNewUrl(id)}>
            <Icon name="hero-plus-micro" class="size-4" />
            {t`New`}
          </Button>
        </div>
        <ErrorMessage message={plans.error} />
        {#if plans.value?.plans.length}
          <ul class="flex flex-col gap-1">
            {#each plans.value.plans.slice(0, PLANS_SHOWN) as plan (plan.slug)}
              {@const count = plan.open_count}
              <li>
                <a href={projectsPlansShowUrl(id, plan.slug)} class="flex items-center justify-between gap-2 rounded px-1 hover:bg-base-content/5">
                  <!-- untranslated: a plan's title, from its file -->
                  <Text class="truncate" title={`plans/${plan.slug}/`}>{plan.title}</Text>
                  <Text tone="muted" size="sm" class="flex-none">
                    {count ? ngettext(msgid`${count} open`, `${count} open`, count) : t`Nothing open`}
                  </Text>
                </a>
              </li>
            {/each}
          </ul>
        {:else if plans.value}
          <Text tone="muted">{t`No plans yet.`}</Text>
        {/if}
        <Button size="sm" class="self-start" href={sections.plans.href}>{t`All plans`}</Button>
      </Panel>
      <Panel as="section">
        <div class="flex items-center gap-2">
          <Icon name={sections.agents.icon} class="size-5" />
          <Heading class="grow">{sections.agents.label}</Heading>
          <Button size="sm" href={projectsAgentsNewUrl(id)}>
            <Icon name="hero-plus-micro" class="size-4" />
            {t`New`}
          </Button>
        </div>
        <ErrorMessage message={agents.error} />
        {#if agents.value?.length}
          <ul class="flex flex-col gap-1">
            {#each agents.value as { agent, status } (agent.id)}
              <li>
                <a href={projectsAgentsShowUrl(id, agent.id)} class="flex items-center justify-between gap-2 rounded px-1 hover:bg-base-content/5">
                  <Text class="truncate">{agent.name}</Text>
                  <AgentStatusBadge {status} />
                </a>
              </li>
            {/each}
          </ul>
        {:else if agents.value}
          <Text tone="muted">{t`No agents yet.`}</Text>
        {/if}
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
        <ErrorMessage message={artifacts.error} />
        {#if artifacts.value?.files.length}
          <ul class="flex flex-col gap-1">
            {#each artifacts.value.files.slice(0, ARTIFACTS_SHOWN) as file (file.path)}
              <li>
                <a href={projectsArtifactsShowUrl(id, file.path)} class="flex items-center gap-2 rounded px-1 hover:bg-base-content/5">
                  <Icon name={artifactIcon(file.kind)} class="size-4 flex-none text-base-content/50" />
                  <!-- untranslated: a file's name -->
                  <Text class="grow truncate" title={file.path}>{artifactName(file.path)}</Text>
                  <Text tone="muted" size="sm" class="flex-none">{timeAgo(Date.parse(file.modified_at))}</Text>
                </a>
              </li>
            {/each}
          </ul>
        {:else if artifacts.value}
          <Text tone="muted">{t`No artifacts yet.`}</Text>
        {/if}
        <Button size="sm" class="self-start" href={sections.artifacts.href}>{t`All artifacts`}</Button>
      </Panel>
    </div>
  {/if}
</PageWithBackground>
