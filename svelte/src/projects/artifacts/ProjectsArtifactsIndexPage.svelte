<!-- The project's artifacts, at /projects/:id/artifacts: every file in
     its artifacts directory, newest first, as tiles. An image shows its
     picture, from the project's link (core/src/app/artifacts_links.rs);
     other kinds show an icon. Asked again every few seconds while
     visible, so a file an agent writes shows up. A tile opens the
     artifact's page. On the left, the files as a tree of folders: a
     folder shows only the tiles in it and under it, All files shows them
     all again, and a file opens its page. On a phone the tree is above
     the tiles. See docs/suggestions/arc-artifacts.md. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { projectsArtifactsShowUrl, projectsShowUrl } from "../../lib/routes.js";
  import { artifactsLinksCreate, artifactsList } from "../../lib/core/index.js";
  import { ErrorMessage, Icon, Panel, Text } from "../../lib/components/index.js";
  import FileTree from "../../lib/arc/components/FileTree.svelte";
  import { fileTreeBuild, fileTreeItemsUnder } from "../../lib/arc/file_tree.js";
  import { fileSize } from "../../lib/file_size.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { timeAgo } from "../agents/components/messages_formats.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import { ARTIFACTS_REFRESH_MS, artifactFolder, artifactIcon, artifactKindLabel, artifactName, artifactUrl } from "./components/artifacts.js";

  const id = pathParams().id;
  const artifacts = loaded(() => artifactsList(id), { table: "app_projects" });
  const link = loaded(() => artifactsLinksCreate(id), { table: "app_projects" });

  /** The folder picked in the tree, "" for every file. */
  let selectedFolder = $state("");

  /** @param {import("../../lib/core/http-api.js").ArtifactFile} file */
  const pathOf = (file) => file.path;

  let tree = $derived(fileTreeBuild(artifacts.value?.files ?? [], pathOf));
  let shownFiles = $derived(fileTreeItemsUnder(artifacts.value?.files ?? [], pathOf, selectedFolder));

  $effect(() => repeatWhileVisible(artifacts.reload, ARTIFACTS_REFRESH_MS));
</script>

<ProjectsSectionPage
  title={t`Artifacts`}
  backHref={projectsShowUrl(id)}
  description={t`The plans, screenshots and pages the agents make, in the project's artifacts directory.`}
>
  {#snippet children(project)}
    <ErrorMessage message={artifacts.error} />
    {#if artifacts.value?.files.length}
      {@const shown = artifacts.value}
      <!-- untranslated: a path -->
      <Text tone="muted" size="sm" class="mb-3 font-mono">{shown.directory}</Text>
      <div class="flex items-start gap-4 max-sm:flex-col">
        <nav
          class="sticky top-4 flex max-h-[calc(100vh-2rem)] w-64 shrink-0 flex-col overflow-y-auto rounded-xl border border-base-300 bg-base-100 p-1.5 shadow-sm max-sm:static max-sm:max-h-none max-sm:w-full"
          aria-label={t`Folders`}
        >
          <button
            type="button"
            onclick={() => (selectedFolder = "")}
            aria-current={selectedFolder === "" ? "true" : undefined}
            class={["flex cursor-pointer items-center gap-1.5 rounded-md px-1.5 py-1 text-left text-xs hover:bg-base-content/5", selectedFolder === "" && "font-semibold"]}
          >
            <Icon name="hero-squares-2x2-micro" class="size-4 flex-none text-base-content/50" />
            {t`All files`}
          </button>
          <FileTree nodes={tree} {selectedFolder} onselectfolder={(path) => (selectedFolder = path)}>
            {#snippet file(node)}
              <a
                href={projectsArtifactsShowUrl(id, node.path)}
                title={node.path}
                class="flex items-center gap-1.5 rounded-md px-1 py-1 text-base-content no-underline hover:bg-base-content/5"
              >
                <Icon name={artifactIcon(node.item.kind)} class="size-4 flex-none text-base-content/50" />
                <!-- untranslated: a file's name -->
                <span class="truncate font-mono text-xs">{node.name}</span>
              </a>
            {/snippet}
          </FileTree>
        </nav>
        <div class="flex w-full min-w-0 flex-1 flex-col gap-3">
          {#if selectedFolder}
            <!-- untranslated: a folder's path -->
            <Text size="sm" class="font-mono">{selectedFolder}/</Text>
          {/if}
          {#if shownFiles.length}
            <ul class="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-3">
              {#each shownFiles as file (file.path)}
                <li>
                  <a
                    href={projectsArtifactsShowUrl(id, file.path)}
                    class="flex h-full flex-col overflow-hidden rounded-box border border-base-content/10 bg-base-100 no-underline hover:border-primary/60"
                  >
                    <div class="flex aspect-[4/3] items-center justify-center bg-base-200">
                      {#if file.kind === "image" && link.value}
                        <img src={artifactUrl(link.value, file)} alt={artifactName(file.path)} loading="lazy" class="size-full object-contain" />
                      {:else}
                        <Icon name={artifactIcon(file.kind)} class="size-10 text-base-content/40" />
                      {/if}
                    </div>
                    <div class="flex min-w-0 flex-col gap-0.5 p-2">
                      <!-- untranslated: a file's name and folder -->
                      <Text size="sm" class="truncate font-medium" title={file.path}>{artifactName(file.path)}</Text>
                      {#if artifactFolder(file.path)}
                        <Text tone="muted" size="sm" class="truncate font-mono text-xs">{artifactFolder(file.path)}/</Text>
                      {/if}
                      <Text tone="muted" size="sm" class="text-xs">
                        {artifactKindLabel(file.kind)} · {fileSize(file.size)} · {timeAgo(Date.parse(file.modified_at))}
                      </Text>
                    </div>
                  </a>
                </li>
              {/each}
            </ul>
          {:else}
            <Text tone="muted">{t`No files in this folder.`}</Text>
          {/if}
        </div>
      </div>
      {#if shown.truncated}
        {@const count = shown.files.length}
        <Text tone="muted" size="sm" class="mt-3">
          {ngettext(msgid`Only the newest ${count} file is shown.`, `Only the newest ${count} files are shown.`, count)}
        </Text>
      {/if}
    {:else if artifacts.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No artifacts yet.`}</Text>
        <Text tone="muted">{t`Plans, screenshots and pages the agents make go in:`}</Text>
        <!-- untranslated: a path -->
        <Text tone="muted" size="sm" class="font-mono">{project.artifacts_directory}</Text>
      </Panel>
    {/if}
  {/snippet}
</ProjectsSectionPage>
