<!-- The New project page, at /projects/new: the repository, picked from
     those in the directories listed in Settings (core/src/app/repositories.rs),
     the project's name, its new branch and the branch it starts from, and
     where its artifacts go. Create makes the worktree and branch on the
     server's machine (core/src/app/projects.rs), then opens the project.
     A blank branch is made from the name, and a blank artifacts directory
     is the repository's default, as the placeholders show. Start an agent
     (claude first, as in the mockup) starts one in the new worktree, in
     the server's first terminal, and opens its page; if it can't start,
     New agent opens instead, to try again. Above the form, a pull
     request's link makes a project of it, or one per pull request of
     its stack (components/ProjectsFromPullRequest.svelte). -->
<script>
  import { jt, t } from "ttag";
  import { agentsCreate, agentsTerminalsList, projectsCreate, repositoriesList } from "../lib/core/index.js";
  import { currentCommunityIdGet } from "../lib/current_community.svelte.js";
  import { loaded } from "../lib/loaded.svelte.js";
  import { errorMessageOf } from "../lib/error_message.js";
  import { navigateToUrl } from "../lib/router.js";
  import { homeUrl, projectsAgentsNewUrl, projectsAgentsShowUrl, projectsShowUrl, settingsProjectsEditUrl } from "../lib/routes.js";
  import {
    Button,
    ErrorMessage,
    Input,
    Label,
    Link,
    Panel,
    Select,
    Text,
    TranslatedParts,
  } from "../lib/components/index.js";
  import PageHeader from "../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../lib/arc/components/PageWithBackground.svelte";
  import ProjectsFromPullRequest from "./components/ProjectsFromPullRequest.svelte";

  /** The agent Create starts in the new worktree, if any. */
  /** @type {"none" | "claude" | "codex"} */
  let firstAgent = $state("claude");
  let project = $state({ repository: "", name: "", branch: "", baseBranch: "main", artifactsDirectory: "" });
  let creating = $state(false);
  let error = $state("");

  const repositories = loaded(async () => {
    const communityId = await currentCommunityIdGet();
    const found = communityId ? (await repositoriesList(communityId)).repositories : [];
    if (found.length === 1) project.repository = found[0].path;
    return found;
  });

  let repository = $derived(repositories.value?.find(({ path }) => path === project.repository));

  // The branch suggested from the name, until one is typed.
  let suggestedBranch = $derived(
    project.name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, ""),
  );
  let suggestedArtifactsDirectory = $derived(
    `${repository?.artifacts_directory ?? "artifacts"}/${project.branch.trim() || suggestedBranch || "branch"}/`,
  );

  /** @param {SubmitEvent} event */
  async function submit(event) {
    event.preventDefault();
    creating = true;
    try {
      const communityId = await currentCommunityIdGet();
      if (!communityId) throw new Error(t`Log in to create a project.`);
      const created = await projectsCreate({
        community_id: communityId,
        name: project.name,
        repository_path: project.repository,
        branch: project.branch,
        base_branch: project.baseBranch,
        artifacts_directory: project.artifactsDirectory,
      });
      if (firstAgent === "none") {
        await navigateToUrl(projectsShowUrl(created.id));
        return;
      }
      try {
        const terminals = await agentsTerminalsList();
        const agent = await agentsCreate(created.id, { name: "", agent: firstAgent, terminal: terminals[0] ?? "tmux" });
        await navigateToUrl(projectsAgentsShowUrl(created.id, agent.id));
      } catch {
        await navigateToUrl(projectsAgentsNewUrl(created.id));
      }
    } catch (problem) {
      error = errorMessageOf(problem);
      creating = false;
    }
  }
</script>

{#snippet settingsLink()}<Link href={settingsProjectsEditUrl()}>{t`Settings`}</Link>{/snippet}

<PageWithBackground>
  <PageHeader backHref={homeUrl()}>
    {t`New project`}
    {#snippet description()}
      {t`A project is one feature: a branch in a worktree of its own.`}
    {/snippet}
  </PageHeader>

  {#if repositories.value?.length}
    <ProjectsFromPullRequest repositories={repositories.value} />
    <div class="divider max-w-2xl">{t`or start a new branch`}</div>
  {/if}

  <Panel as="section" class="max-w-2xl">
  <form class="flex flex-col gap-4" onsubmit={submit}>
    <Label text={t`Repository`}>
      <ErrorMessage message={repositories.error} />
      {#if repositories.value?.length}
        <Select bind:value={project.repository} required>
          <option value="" disabled>{t`Pick a repository`}</option>
          {#each repositories.value as found (found.path)}
            <option value={found.path}>{found.label}</option>
          {/each}
        </Select>
        {#if repository}
          <!-- untranslated: a path -->
          <Text tone="muted" size="sm" class="font-mono">{repository.path}</Text>
        {/if}
      {:else if repositories.value}
        <Text tone="muted" size="sm">
          <TranslatedParts parts={jt`No repositories found. List the directories they are in, in ${settingsLink}.`} />
        </Text>
      {/if}
    </Label>
    <Label text={t`Name`}>
      <Input bind:value={project.name} placeholder={t`Sign-in providers`} required />
    </Label>
    <div class="flex flex-wrap items-start gap-4">
      <Label text={t`Branch`} class="min-w-60 flex-1">
        <!-- untranslated: a branch name -->
        <Input bind:value={project.branch} class="font-mono" placeholder={suggestedBranch || "sign-in-providers"} spellcheck="false" />
      </Label>
      <Label text={t`From`} class="w-36">
        <Input bind:value={project.baseBranch} class="font-mono" spellcheck="false" required />
      </Label>
    </div>
    <Label text={t`Artifacts directory`}>
      <Input bind:value={project.artifactsDirectory} class="font-mono" placeholder={suggestedArtifactsDirectory} spellcheck="false" />
      <Text tone="muted" size="sm">{t`Arc doesn't change .gitignore: inside a repository, add it there yourself to keep it out of git.`}</Text>
    </Label>

    <Label text={t`Start an agent`}>
      <Select bind:value={firstAgent}>
        <option value="none">{t`Not now`}</option>
        <!-- untranslated: a program's name -->
        <option value="claude">claude</option>
        <!-- untranslated: a program's name -->
        <option value="codex">codex</option>
      </Select>
      <Text tone="muted" size="sm">{t`It starts in the new worktree, and its page opens.`}</Text>
    </Label>

    <ErrorMessage message={error} />

    <div class="flex justify-end gap-2">
      <Button variant="ghost" href={homeUrl()}>{t`Cancel`}</Button>
      <Button variant="primary" type="submit" disabled={creating}>{creating ? t`Creating…` : t`Create project`}</Button>
    </div>
  </form>
  </Panel>
</PageWithBackground>
