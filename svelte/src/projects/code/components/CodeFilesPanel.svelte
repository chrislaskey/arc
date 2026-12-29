<!-- The changed files, a rounded section on the right of the Code page,
     in its sticky column: a tree of their folders, as GitHub's, with each
     file's status, name and line counts. A click on a file scrolls to its
     code; on a folder, hides or shows it. Close hides the panel. The
     search box above the tree keeps the files whose path holds every
     word typed, so a word can name a folder or a file. -->
<script>
  import { t } from "ttag";
  import { Icon, Input, Text } from "../../../lib/components/index.js";
  import FileTree from "../../../lib/arc/components/FileTree.svelte";
  import { fileTreeBuild } from "../../../lib/arc/file_tree.js";
  import { CHANGE_STYLES, changeLabel, codeFileElementId } from "./change_styles.js";
  import LineCounts from "./LineCounts.svelte";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").FileChange[]} files in the order the page draws them
   * @property {() => void} onclose
   */

  /** @type {Props} */
  let { files, onclose } = $props();

  let search = $state("");
  let searchWords = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  let foundFiles = $derived(
    searchWords.length === 0
      ? files
      : files.filter((file) => searchWords.every((word) => file.path.toLowerCase().includes(word))),
  );
  let tree = $derived(fileTreeBuild(foundFiles, (file) => file.path));
  let indexByPath = $derived(new Map(files.map((file, index) => [file.path, index])));

  /** @param {number} index */
  function scrollToFile(index) {
    document.getElementById(codeFileElementId(index))?.scrollIntoView({ behavior: "smooth", block: "start" });
  }
</script>

<aside class="flex min-h-0 shrink flex-col overflow-hidden rounded-xl border border-base-300 bg-base-100 shadow-sm">
  <div class="flex h-11 shrink-0 items-center gap-2 border-b border-base-content/10 pr-1.5 pl-4">
    <span class="text-sm font-semibold">{t`Files`}</span>
    <span class="font-mono text-[11px] text-base-content/50">
      {searchWords.length > 0 ? `${foundFiles.length} / ${files.length}` : files.length}
    </span>
    <button
      type="button"
      onclick={onclose}
      title={t`Hide the files`}
      aria-label={t`Hide the files`}
      class="ml-auto flex size-7 cursor-pointer items-center justify-center rounded-md text-base-content/60 hover:bg-base-content/10"
    >
      <Icon name="hero-chevron-double-right-micro" class="size-4" />
    </button>
  </div>
  <div class="shrink-0 border-b border-base-content/10 p-1.5">
    <Input
      type="search"
      bind:value={search}
      placeholder={t`Search the files`}
      aria-label={t`Search the files by folder and name`}
      class="input-sm"
      onkeydown={(/** @type {KeyboardEvent} */ event) => {
        if (event.key === "Escape") search = "";
      }}
    />
  </div>
  <div class="overflow-y-auto p-1.5">
    {#if foundFiles.length === 0}
      <Text tone="muted" size="sm" class="px-2 py-1">{t`No files match.`}</Text>
    {/if}
    <FileTree nodes={tree}>
      {#snippet file(node)}
        {@const change = node.item}
        <button
          type="button"
          onclick={() => scrollToFile(indexByPath.get(change.path) ?? 0)}
          title={change.path}
          class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-base-content/5"
        >
          <span class={["size-2 shrink-0 rounded-full", CHANGE_STYLES[change.status].dot]} title={changeLabel(change.status)}></span>
          <!-- untranslated: a file's name -->
          <span class="min-w-0 flex-1 truncate font-mono text-xs">{node.name}</span>
          <LineCounts added={change.added_line_count} removed={change.removed_line_count} />
        </button>
      {/snippet}
    </FileTree>
  </div>
</aside>
