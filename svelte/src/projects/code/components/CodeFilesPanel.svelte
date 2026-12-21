<!-- The changed files, a rounded section on the left of the Code page's
     dotted background: each file's status, name and line counts. A
     click scrolls to the file's code. Close hides the panel. -->
<script>
  import { t } from "ttag";
  import { Icon } from "../../../lib/components/index.js";
  import { CHANGE_STYLES, changeLabel, codeFileElementId } from "./change_styles.js";
  import LineCounts from "./LineCounts.svelte";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").FileChange[]} files
   * @property {() => void} onclose
   */

  /** @type {Props} */
  let { files, onclose } = $props();

  /** @param {string} path */
  function fileName(path) {
    return path.split("/").pop() ?? path;
  }

  /** @param {string} path */
  function directory(path) {
    const slash = path.lastIndexOf("/");
    return slash < 0 ? "" : path.slice(0, slash);
  }

  /** @param {number} index */
  function scrollToFile(index) {
    document.getElementById(codeFileElementId(index))?.scrollIntoView({ behavior: "smooth", block: "start" });
  }
</script>

<aside
  class="sticky top-4 flex max-h-[calc(100vh-2rem)] w-64 shrink-0 flex-col overflow-hidden rounded-xl border border-base-300 bg-base-100 shadow-sm max-sm:static max-sm:max-h-none max-sm:w-full"
>
  <div class="flex h-11 shrink-0 items-center gap-2 border-b border-base-content/10 pr-1.5 pl-4">
    <span class="text-sm font-semibold">{t`Files`}</span>
    <span class="font-mono text-[11px] text-base-content/50">{files.length}</span>
    <button
      type="button"
      onclick={onclose}
      title={t`Hide the files`}
      aria-label={t`Hide the files`}
      class="ml-auto flex size-7 cursor-pointer items-center justify-center rounded-md text-base-content/60 hover:bg-base-content/10"
    >
      <Icon name="hero-chevron-double-left-micro" class="size-4" />
    </button>
  </div>
  <ul class="overflow-y-auto p-1.5">
    {#each files as file, index (file.path)}
      <li>
        <button
          type="button"
          onclick={() => scrollToFile(index)}
          title={file.path}
          class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-base-content/5"
        >
          <span class={["size-2 shrink-0 rounded-full", CHANGE_STYLES[file.status].dot]} title={changeLabel(file.status)}></span>
          <span class="min-w-0 flex-1 leading-4">
            <span class="block truncate font-mono text-xs">{fileName(file.path)}</span>
            {#if directory(file.path)}
              <span class="block truncate font-mono text-[10px] text-base-content/50">{directory(file.path)}</span>
            {/if}
          </span>
          <LineCounts added={file.added_line_count} removed={file.removed_line_count} />
        </button>
      </li>
    {/each}
  </ul>
</aside>
