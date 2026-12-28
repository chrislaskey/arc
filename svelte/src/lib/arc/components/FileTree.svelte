<!-- Files as a tree of folders (lib/arc/file_tree.js), each level
     indented. A folder's chevron hides or shows what is in it. A click on
     its name does too, or, given `onselectfolder`, picks it, marked with
     `selectedFolder`. Each file's row is the `file` snippet's. -->
<script>
  import { SvelteSet } from "svelte/reactivity";
  import { Icon } from "../../components/index.js";

  /**
   * @typedef {Object} Props
   * @property {import("../file_tree.js").FileTreeNode<any>[]} nodes
   * @property {import("svelte").Snippet<[import("../file_tree.js").FileTreeFile<any>]>} file a file's row
   * @property {string | null} [selectedFolder] the folder picked, "" for all
   * @property {(path: string) => void} [onselectfolder]
   */

  /** @type {Props} */
  let { nodes, file, selectedFolder = null, onselectfolder } = $props();

  const hiddenFolders = new SvelteSet();

  /** @param {string} path */
  function toggle(path) {
    if (hiddenFolders.has(path)) hiddenFolders.delete(path);
    else hiddenFolders.add(path);
  }

  /** @param {string} path */
  function folderClicked(path) {
    if (!onselectfolder) return toggle(path);
    hiddenFolders.delete(path);
    onselectfolder(path);
  }
</script>

{#snippet level(/** @type {import("../file_tree.js").FileTreeNode<any>[]} */ levelNodes, /** @type {number} */ depth)}
  <ul class="flex flex-col">
    {#each levelNodes as node (node.path)}
      <li>
        {#if node.kind === "folder"}
          {@const open = !hiddenFolders.has(node.path)}
          <div
            class={[
              "flex items-center rounded-md hover:bg-base-content/5",
              selectedFolder === node.path && "font-semibold",
            ]}
            style:padding-left="{depth * 0.75}rem"
          >
            <button
              type="button"
              onclick={() => toggle(node.path)}
              aria-expanded={open}
              aria-label={node.name}
              class="flex size-6 flex-none cursor-pointer items-center justify-center text-base-content/50"
            >
              <Icon name={open ? "hero-chevron-down-micro" : "hero-chevron-right-micro"} class="size-3.5" />
            </button>
            <button
              type="button"
              onclick={() => folderClicked(node.path)}
              aria-current={selectedFolder === node.path ? "true" : undefined}
              title={node.path}
              class="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 py-1 pr-2 text-left"
            >
              <Icon name={open ? "hero-folder-open-micro" : "hero-folder-micro"} class="size-4 flex-none text-base-content/50" />
              <!-- untranslated: a folder's name -->
              <span class="truncate font-mono text-xs">{node.name}</span>
            </button>
          </div>
          {#if open}
            {@render level(node.children, depth + 1)}
          {/if}
        {:else}
          <div style:padding-left="{depth * 0.75 + 1}rem">{@render file(node)}</div>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{@render level(nodes, 0)}
