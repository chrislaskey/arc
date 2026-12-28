<!-- Arc's home page, at /home (and / in the apps): the projects in the
     current community, newest first, each one feature in a worktree of
     its own, with its status, and New project. Closed and merged projects
     are hidden until Show closed is switched on. Signed out, Log in. -->
<script>
  import { t } from "ttag";
  import { hasDeviceAccounts, projectsList } from "../lib/core/index.js";
  import { currentUser } from "../lib/current_user.svelte.js";
  import { currentCommunityIdGet } from "../lib/current_community.svelte.js";
  import { loaded } from "../lib/loaded.svelte.js";
  import { accountsIndexUrl, accountsSignInUrl, projectsNewUrl, projectsShowUrl } from "../lib/routes.js";
  import { Badge, Button, Checkbox, ErrorMessage, Icon, Panel, Text } from "../lib/components/index.js";
  import PageHeader from "../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../lib/arc/components/PageWithBackground.svelte";
  import { folderNameOf } from "../lib/arc/paths.js";
  import { projectStatusLabel } from "../lib/arc/project_statuses.js";

  const projects = loaded(
    async () => {
      if (!currentUser.value) return [];
      const communityId = await currentCommunityIdGet();
      return communityId ? await projectsList(communityId) : [];
    },
    { table: "app_projects" },
  );
  let closedShown = $state(false);
  let shownProjects = $derived(projects.value?.filter((project) => closedShown || project.status === "active"));
  let closedCount = $derived(projects.value?.filter((project) => project.status !== "active").length ?? 0);

  // Home is open to anyone, so the person may be known only after it opens
  let userId = $derived(currentUser.value?.id);
  let listedFor = currentUser.value?.id;
  $effect(() => {
    if (userId === listedFor) return;
    listedFor = userId;
    projects.reload();
  });
</script>

<PageWithBackground>
  <PageHeader>
    {t`Projects`}
    {#snippet description()}
      {t`Each project is one feature: a branch in a worktree of its own, with its agents, code and artifacts.`}
    {/snippet}
    {#snippet actions()}
      {#if currentUser.value}
        <Button variant="primary" href={projectsNewUrl()}>
          <Icon name="hero-plus-micro" class="size-4" />
          {t`New project`}
        </Button>
      {:else}
        <Button variant="primary" href={hasDeviceAccounts ? accountsIndexUrl() : accountsSignInUrl()}>{t`Log in`}</Button>
      {/if}
    {/snippet}
  </PageHeader>

  {#if currentUser.value}
    {#if projects.needsConnection}
      <Text tone="muted">{t`Projects need a connection to the server.`}</Text>
    {/if}
    <ErrorMessage message={projects.error} />
    {#if closedCount}
      <Checkbox toggle size="sm" tone="muted" class="mb-3 w-fit" bind:checked={closedShown}>{t`Show closed`}</Checkbox>
    {/if}
    {#if shownProjects?.length}
      <ul class="flex flex-col gap-2">
        {#each shownProjects as project (project.id)}
          <li>
            <a href={projectsShowUrl(project.id)} class="block rounded-box hover:bg-base-content/5">
              <Panel layout="row" class="items-center justify-between gap-4">
                <div class="min-w-0">
                  <Text class="truncate font-medium">{project.name}</Text>
                  <!-- untranslated: a repository and a branch -->
                  <Text tone="muted" size="sm" class="truncate font-mono">
                    {folderNameOf(project.repository_path)} · {project.branch}
                  </Text>
                </div>
                <div class="flex flex-none items-center gap-3">
                  <Badge>{projectStatusLabel(project.status)}</Badge>
                  <Icon name="hero-chevron-right-micro" class="size-4 text-base-content/40" />
                </div>
              </Panel>
            </a>
          </li>
        {/each}
      </ul>
    {:else if projects.value?.length}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No open projects.`}</Text>
        <Text tone="muted">{t`Show closed lists the closed ones.`}</Text>
      </Panel>
    {:else if projects.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No projects yet.`}</Text>
        <Text tone="muted">{t`New project makes a worktree on a new branch, ready for its first agent.`}</Text>
      </Panel>
    {/if}
  {/if}
</PageWithBackground>
