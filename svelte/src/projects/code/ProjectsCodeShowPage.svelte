<!-- The project's code, at /projects/:id/code: what its worktree changed
     against its base branch, commits and uncommitted changes alike, read
     on the server's disk (core/src/app/code_changes.rs). On a dotted
     background, the files panel on the left, which can be hidden, and
     each file's code on the right, a change in a Rust or Elixir function
     shown with the whole function. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { pathParams } from "../../lib/router.js";
  import { codeChangesList } from "../../lib/core/index.js";
  import { ErrorMessage, Icon, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import CodeFile from "./components/CodeFile.svelte";
  import CodeFilesPanel from "./components/CodeFilesPanel.svelte";

  const projectId = pathParams().id;
  const changes = loaded(() => codeChangesList(projectId), { table: "app_projects" });

  let filesOpen = $state(true);
</script>

<ProjectsSectionPage title={t`Code`}>
  {#snippet children(project)}
    <ErrorMessage message={changes.error} />
    {#if changes.loading}
      <Text tone="muted">{t`Reading the changes…`}</Text>
    {:else if changes.value && changes.value.files.length === 0}
      {@const baseBranch = project.base_branch}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No changes yet.`}</Text>
        <Text tone="muted">{t`This branch has nothing new against ${baseBranch}.`}</Text>
      </Panel>
    {:else if changes.value}
      {@const files = changes.value.files}
      {@const baseBranch = changes.value.base_branch}
      <Text tone="muted" size="sm" class="mb-2">
        {ngettext(
          msgid`${files.length} changed file against ${baseBranch}`,
          `${files.length} changed files against ${baseBranch}`,
          files.length,
        )}
      </Text>
      <div class="dot-grid -mx-2 flex items-start gap-4 rounded-2xl p-2 sm:p-4 max-sm:flex-col">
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
  {/snippet}
</ProjectsSectionPage>
