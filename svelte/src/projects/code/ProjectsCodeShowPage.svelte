<!-- The project's code, at /projects/:id/code: what its worktree changed
     against its base branch, commits and uncommitted changes alike, read
     on the server's disk (core/src/app/code_changes.rs). Beside the
     title, the Git menu; above the code, the git status line. The files
     panel on the left, which can be hidden, and
     each file's code on the right, a change in a Rust or Elixir function
     shown with the whole function. A merged or closed project has no
     worktree, so its page says so instead. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { pathParams } from "../../lib/router.js";
  import { codeChangesList } from "../../lib/core/index.js";
  import { currentProject } from "../../lib/arc/current_project.svelte.js";
  import { Alert, ErrorMessage, Icon, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import CodeFile from "./components/CodeFile.svelte";
  import CodeFilesPanel from "./components/CodeFilesPanel.svelte";
  import GitMenu from "./components/GitMenu.svelte";
  import GitStatusLine from "./components/GitStatusLine.svelte";

  const projectId = pathParams().id;
  const changes = loaded(() => codeChangesList(projectId), { table: "app_projects" });

  let filesOpen = $state(true);
  /** What the last commit or rebase did. */
  let gitMessage = $state("");
  /**
   * The project as a merge or a close left it.
   * @type {import("../../lib/core/http-api.js").Project | null}
   */
  let finishedProject = $state(null);

  /** @param {string} message */
  async function gitChanged(message) {
    gitMessage = message;
    await changes.reload();
  }

  /** @param {import("../../lib/core/http-api.js").Project} project */
  function gitFinished(project) {
    gitMessage = "";
    finishedProject = project;
    currentProject.value = project;
  }
</script>

<ProjectsSectionPage title={t`Code`}>
  {#snippet actions()}
    {#if changes.value?.git && !finishedProject}
      <GitMenu
        {projectId}
        git={changes.value.git}
        baseBranch={changes.value.base_branch}
        onchanged={gitChanged}
        onfinished={gitFinished}
      />
    {/if}
  {/snippet}
  {#snippet children(loadedProject)}
    {@const project = finishedProject ?? loadedProject}
    {@const baseBranch = project.base_branch}
    {@const branch = project.branch}
    {#if project.status === "merged"}
      <Panel class="items-center py-10 text-center">
        <Text>{t`This project was merged into ${baseBranch}.`}</Text>
        <Text tone="muted">{t`Its worktree was removed and its branch deleted, so it has no changes to show.`}</Text>
      </Panel>
    {:else if project.status === "closed"}
      <Panel class="items-center py-10 text-center">
        <Text>{t`This project was turned into a branch.`}</Text>
        <Text tone="muted">{t`Its worktree was removed and the branch ${branch} kept, so it has no changes to show.`}</Text>
      </Panel>
    {:else}
      <ErrorMessage message={changes.error} />
      {#if gitMessage}
        <Alert tone="success" class="mb-3">{gitMessage}</Alert>
      {/if}
      {#if changes.loading}
        <Text tone="muted">{t`Reading the changes…`}</Text>
      {:else if changes.value}
        {@const files = changes.value.files}
        <div class="mb-2 flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          {#if changes.value.git}<GitStatusLine git={changes.value.git} />{/if}
          {#if files.length > 0}
            <Text tone="muted" size="sm">
              {ngettext(
                msgid`${files.length} changed file against ${baseBranch}`,
                `${files.length} changed files against ${baseBranch}`,
                files.length,
              )}
            </Text>
          {/if}
        </div>
        {#if files.length === 0}
          <Panel class="items-center py-10 text-center">
            <Text>{t`No changes yet.`}</Text>
            <Text tone="muted">{t`This branch has nothing new against ${baseBranch}.`}</Text>
          </Panel>
        {:else}
          <div class="flex items-start gap-4 max-sm:flex-col">
            {#if filesOpen}
              <CodeFilesPanel {files} onclose={() => (filesOpen = false)} />
            {:else}
              <button
                type="button"
                onclick={() => (filesOpen = true)}
                title={t`Show the files`}
                aria-label={t`Show the files`}
                class="sticky top-4 flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-xl border border-base-300 bg-base-100 text-base-content/60 shadow-sm hover:text-base-content max-sm:static"
              >
                <Icon name="hero-chevron-double-right-micro" class="size-4" />
              </button>
            {/if}
            <div class="flex w-full min-w-0 flex-1 flex-col gap-4">
              {#each files as file, index (file.path)}
                <CodeFile {file} {index} />
              {/each}
            </div>
          </div>
        {/if}
      {/if}
    {/if}
  {/snippet}
</ProjectsSectionPage>
