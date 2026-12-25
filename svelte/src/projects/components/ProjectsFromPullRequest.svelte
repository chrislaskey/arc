<!-- New project's section for a GitHub pull request's link
     (core/src/app/pull_requests.rs). Pasting the link finds the repository
     it belongs to among those listed in Settings. Preview fetches the pull
     request's branches on the server, then checks for a stack and fetches
     its other branches, each step with its own message. The list shows the
     projects Create makes, one per open pull request, bottom to top. One
     with an active project on its branch already links to it, and Create
     keeps it rather than making another. Create then opens the pasted
     pull request's project. Without gh on the server, a banner says how
     to turn this on, in place of the section. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import {
    githubCliGet,
    pullRequestsCreateProjects,
    pullRequestsFetch,
    pullRequestsFetchStack,
    pullRequestsMatchRepository,
  } from "../../lib/core/index.js";
  import { currentCommunityIdGet } from "../../lib/current_community.svelte.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { navigateToUrl } from "../../lib/router.js";
  import { projectsShowUrl } from "../../lib/routes.js";
  import { Alert, Badge, Button, ErrorMessage, Input, Label, Link, Panel, Select, Text } from "../../lib/components/index.js";

  /** @type {{ repositories: {path: string, label: string}[] }} */
  let { repositories } = $props();

  const githubCli = loaded(githubCliGet);

  /** How long typing pauses before the link is read. */
  const MATCH_DELAY_MS = 300;

  let url = $state("");
  let repositoryPath = $state("");
  /** @type {import("../../lib/core/http-api.js").RepositoryMatch | null} */
  let matched = $state(null);
  let matchError = $state("");
  /** @typedef {"idle" | "fetching" | "checking_stack" | "previewed" | "creating"} Phase */
  let phase = $state(/** @type {Phase} */ ("idle"));
  /** @type {import("../../lib/core/http-api.js").PullRequestFetched | null} */
  let fetched = $state(null);
  /** @type {import("../../lib/core/http-api.js").PullRequestStack | null} */
  let stack = $state(null);
  let stackError = $state("");
  let error = $state("");
  /** @type {import("../../lib/core/http-api.js").PullRequestProject[]} */
  let made = $state([]);

  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let matchTimer;
  let matchRequest = 0;

  // The pull requests Create makes projects for: the stack's, or the pasted one.
  let pullRequests = $derived(stack?.pull_requests ?? (fetched ? [fetched.pull_request] : []));
  let openCount = $derived(pullRequests.filter(({ state }) => state === "open").length);
  // The open ones with no active project on their branch yet: those Create makes.
  let newCount = $derived(
    pullRequests.filter(({ number, state }) => state === "open" && !existingOf(number)).length,
  );
  // Each branch once, as its first fetch left it.
  let branches = $derived([
    ...(fetched?.branches ?? []),
    ...(stack?.branches ?? []).filter(({ branch }) => !fetched?.branches.some((first) => first.branch === branch)),
  ]);
  let busy = $derived(phase === "fetching" || phase === "checking_stack" || phase === "creating");

  function previewReset() {
    phase = "idle";
    fetched = null;
    stack = null;
    stackError = "";
    error = "";
    made = [];
  }

  function urlChanged() {
    previewReset();
    matched = null;
    matchError = "";
    clearTimeout(matchTimer);
    if (!url.trim()) return;
    matchTimer = setTimeout(matchRepository, MATCH_DELAY_MS);
  }

  async function matchRepository() {
    const request = ++matchRequest;
    try {
      const communityId = await currentCommunityIdGet();
      if (!communityId) throw new Error(t`Log in to create a project.`);
      const found = await pullRequestsMatchRepository(communityId, url.trim());
      if (request !== matchRequest) return;
      matched = found;
      if (found.repository) repositoryPath = found.repository.path;
    } catch (problem) {
      if (request === matchRequest) matchError = errorMessageOf(problem);
    }
  }

  async function preview() {
    previewReset();
    const communityId = await currentCommunityIdGet();
    if (!communityId) {
      error = t`Log in to create a project.`;
      return;
    }
    const request = { community_id: communityId, url: url.trim(), repository_path: repositoryPath };
    phase = "fetching";
    try {
      fetched = await pullRequestsFetch(request);
    } catch (problem) {
      error = errorMessageOf(problem);
      phase = "idle";
      return;
    }
    phase = "checking_stack";
    try {
      stack = await pullRequestsFetchStack(request);
    } catch (problem) {
      // The pasted pull request alone can still be made.
      stackError = errorMessageOf(problem);
    }
    phase = "previewed";
  }

  async function create() {
    phase = "creating";
    error = "";
    try {
      const communityId = await currentCommunityIdGet();
      if (!communityId) throw new Error(t`Log in to create a project.`);
      made = await pullRequestsCreateProjects({
        community_id: communityId,
        repository_path: repositoryPath,
        pull_requests: pullRequests,
      });
      const pasted = made.find(({ number }) => number === fetched?.pull_request.number);
      if (pasted?.project && made.every(({ project }) => project)) {
        await navigateToUrl(projectsShowUrl(pasted.project.id));
        return;
      }
    } catch (problem) {
      error = errorMessageOf(problem);
    }
    phase = "previewed";
  }

  /** @param {import("../../lib/core/http-api.js").FetchedBranch} fetchedBranch */
  function branchOutcome({ branch, outcome, reason }) {
    if (outcome === "created") return t`${branch}: made from the pull request`;
    if (outcome === "up_to_date") return t`${branch}: up to date`;
    if (outcome === "fast_forwarded") return t`${branch}: fast-forwarded`;
    return t`${branch}: kept as it is, since ${reason}`;
  }

  /** @param {number} number */
  function existingOf(number) {
    return stack?.existing_projects.find((existing) => existing.number === number)?.project;
  }

  /** @param {number} number */
  function madeOf(number) {
    return made.find((project) => project.number === number);
  }
</script>

{#if githubCli.value && !githubCli.value.installed}
  <Alert tone="info" class="max-w-2xl">
    <Text>
      {t`To make projects from a GitHub pull request's link, and from every pull request of its stack, install the GitHub CLI, gh, on the server's machine and sign in with gh auth login.`}
    </Text>
  </Alert>
{:else if !githubCli.loading}
<Panel as="section" class="max-w-2xl gap-4">
  <Label text={t`From a GitHub pull request`}>
    <!-- untranslated: a link's form -->
    <Input
      bind:value={url}
      oninput={urlChanged}
      class="font-mono"
      placeholder="https://github.com/owner/repository/pull/12"
      spellcheck="false"
    />
    <ErrorMessage message={matchError} />
  </Label>

  {#if matched}
    <Label text={t`Repository`}>
      <Select bind:value={repositoryPath} onchange={previewReset} required>
        <option value="" disabled>{t`Pick a repository`}</option>
        {#each repositories as found (found.path)}
          <option value={found.path}>{found.label}</option>
        {/each}
      </Select>
      {#if !matched.repository}
        {@const name = matched.link.name}
        <Text tone="muted" size="sm">{t`No repository listed in Settings is ${name}. Pick the one it is.`}</Text>
      {/if}
    </Label>

    <div class="flex justify-end">
      <Button onclick={preview} disabled={busy || !repositoryPath}>{t`Preview`}</Button>
    </div>
  {/if}

  {#if phase === "fetching"}
    <Text tone="muted">{t`Fetching the pull request's branch…`}</Text>
  {:else if phase === "checking_stack"}
    <Text tone="muted">{t`Checking whether it is part of a stack…`}</Text>
  {/if}

  <ErrorMessage message={error} />

  {#if pullRequests.length > 0}
    {#if stack?.stack_number}
      {@const stackNumber = stack.stack_number}
      {@const count = pullRequests.length}
      <Text>
        {ngettext(
          msgid`It is part of stack ${stackNumber}, of ${count} pull request:`,
          `It is part of stack ${stackNumber}, of ${count} pull requests:`,
          count,
        )}
      </Text>
    {:else if stack}
      <Text>{t`It is not part of a stack.`}</Text>
    {:else if stackError}
      <ErrorMessage message={t`Checking for a stack failed: ${stackError}`} />
    {/if}

    <ol class="flex flex-col gap-2">
      {#each pullRequests as pullRequest (pullRequest.number)}
        {@const number = pullRequest.number}
        {@const result = madeOf(number)}
        {@const existing = existingOf(number)}
        <li class="flex flex-col gap-1 rounded-box border border-base-300 px-3 py-2">
          <div class="flex flex-wrap items-center gap-2">
            <!-- untranslated: a pull request's number and title -->
            <Link href={pullRequest.url} target="_blank" rel="noreferrer">#{number}</Link>
            <Text class="flex-1">{pullRequest.title}</Text>
            {#if number === fetched?.pull_request.number}<Badge tone="primary">{t`Pasted`}</Badge>{/if}
            {#if pullRequest.state === "merged"}<Badge tone="ghost">{t`Merged, no project`}</Badge>{/if}
            {#if pullRequest.state === "closed"}<Badge tone="ghost">{t`Closed, no project`}</Badge>{/if}
            {#if existing}<Badge>{t`Already a project`}</Badge>{/if}
          </div>
          <!-- untranslated: branch names -->
          <Text tone="muted" size="sm" class="font-mono">{pullRequest.head_branch} ← {pullRequest.base_branch}</Text>
          {#if result?.project ?? existing}
            {@const project = result?.project ?? existing}
            {#if project}<Link href={projectsShowUrl(project.id)}>{t`Open its project`}</Link>{/if}
          {:else if result?.error}
            <ErrorMessage message={result.error} />
          {/if}
        </li>
      {/each}
    </ol>

    {#if branches.length > 0}
      <ul class="flex flex-col">
        {#each branches as fetchedBranch (fetchedBranch.branch)}
          <li>
            <Text tone={fetchedBranch.outcome === "kept_local" ? "warning" : "muted"} size="sm">{branchOutcome(fetchedBranch)}</Text>
          </li>
        {/each}
      </ul>
    {/if}

    {#if made.length === 0}
      <div class="flex justify-end">
        <Button variant="primary" onclick={create} disabled={busy || openCount === 0}>
          {#if phase === "creating"}
            {t`Creating…`}
          {:else if newCount === 0}
            {t`Open the project`}
          {:else}
            {ngettext(msgid`Create ${newCount} project`, `Create ${newCount} projects`, newCount)}
          {/if}
        </Button>
      </div>
    {/if}
  {/if}
</Panel>
{/if}
