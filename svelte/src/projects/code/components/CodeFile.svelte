<!-- One changed file of the Code page, a rounded section on the dotted
     background, as Code Reviewer's ledger shows a file: a header with its
     status, path and line counts, which opens and closes it, then its
     lines with syntax colours. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { Icon, Text } from "../../../lib/components/index.js";
  import CodeLines from "../../../lib/arc/components/CodeLines.svelte";
  import { languageForPath } from "../../../lib/arc/syntax_highlight.js";
  import { CHANGE_STYLES, changeLabel, codeFileElementId } from "./change_styles.js";
  import LineCounts from "./LineCounts.svelte";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").FileChange} file
   * @property {number} index the file's place in the list, for its element id
   */

  /** @type {Props} */
  let { file, index } = $props();

  let open = $state(true);
  let language = $derived(languageForPath(file.path));
</script>

<section id={codeFileElementId(index)} class="scroll-mt-4 overflow-hidden rounded-xl border border-base-300 bg-base-100 shadow-sm">
  <button
    type="button"
    onclick={() => (open = !open)}
    aria-expanded={open}
    class="flex h-11 w-full cursor-pointer items-center gap-3 px-4 text-left"
  >
    <Icon name={open ? "hero-chevron-down-micro" : "hero-chevron-right-micro"} class="size-4 shrink-0 text-base-content/50" />
    <span class={["size-2.5 shrink-0 rounded-full", CHANGE_STYLES[file.status].dot]} title={changeLabel(file.status)}></span>
    <span class="min-w-0 truncate font-mono text-xs font-semibold">{file.path}</span>
    {#if file.previous_path}
      <span class="min-w-0 truncate font-mono text-[11px] text-base-content/50">← {file.previous_path}</span>
    {/if}
    <LineCounts added={file.added_line_count} removed={file.removed_line_count} class="ml-auto" />
  </button>

  {#if open}
    <div class="border-t border-base-content/10 pt-2">
      {#if file.is_binary}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">{t`The contents of a binary file are not shown.`}</Text>
      {:else if file.lines.length === 0}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">{t`No lines changed.`}</Text>
      {:else}
        <CodeLines lines={file.lines} {language} />
      {/if}
      {#if file.omitted_line_count > 0}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">
          {ngettext(
            msgid`${file.omitted_line_count} more line is not shown.`,
            `${file.omitted_line_count} more lines are not shown.`,
            file.omitted_line_count,
          )}
        </Text>
      {/if}
    </div>
  {/if}
</section>
