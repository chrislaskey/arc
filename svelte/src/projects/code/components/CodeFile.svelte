<!-- One changed file of the Code page, a rounded section, as Code
     Reviewer's ledger shows a file: a header with its
     status, path and line counts, which opens and closes it, then its
     lines with syntax colours. Each line of the new side takes a review
     comment (its +), and shows the comments on it under it; a comment
     whose line the file no longer shows comes after the lines.
     `revealed` opens the file to show a comment in it, a resolved one
     included. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { Icon, Text } from "../../../lib/components/index.js";
  import CodeLines from "../../../lib/arc/components/CodeLines.svelte";
  import { languageForPath } from "../../../lib/arc/syntax_highlight.js";
  import { CHANGE_STYLES, changeLabel, codeFileElementId } from "./change_styles.js";
  import LineCounts from "./LineCounts.svelte";
  import ReviewsCommentBox from "../../../lib/arc/reviews/ReviewsCommentBox.svelte";
  import ReviewsCommentForm from "../../../lib/arc/reviews/ReviewsCommentForm.svelte";
  import { commentsInFile } from "../../../lib/arc/reviews/reviews.js";

  /** @typedef {{ path: string, start: number, end: number }} LineRange */

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").FileChange} file
   * @property {number} index the file's place in the list, for its element id
   * @property {string} projectId
   * @property {import("../../../lib/core/http-api.js").ReviewWithComments[]} reviews
   * @property {Map<string, import("../../../lib/core/http-api.js").ReviewCommentAnswers>} answersByComment
   * @property {string} draftName what the next comment's review is called
   * @property {LineRange | null} selection the lines selected, in any file
   * @property {LineRange | null} composer where a new comment is being written, in any file
   * @property {{ path: string, commentId: string } | null} revealed the comment the Reviews panel shows
   * @property {(path: string, line: number) => void} onaddcomment
   * @property {(path: string, line: number, extend: boolean) => void} onselectline
   * @property {() => void} oncancelcomment
   * @property {() => Promise<void> | void} onchanged after a comment was written or changed
   */

  /** @type {Props} */
  let {
    file,
    index,
    projectId,
    reviews,
    answersByComment,
    draftName,
    selection,
    composer,
    revealed,
    onaddcomment,
    onselectline,
    oncancelcomment,
    onchanged,
  } = $props();

  let open = $state(true);
  let language = $derived(languageForPath(file.path));
  let shownLines = $derived(new Set(file.lines.map((line) => line.new_number).filter((number) => number !== null)));
  let comments = $derived(commentsInFile(reviews, file.path, shownLines, revealed?.commentId ?? null));
  let selected = $derived(selection?.path === file.path ? selection : null);

  $effect(() => {
    if (revealed?.path === file.path) open = true;
  });
</script>

{#snippet belowLine(/** @type {number} */ number)}
  {#each comments.byLine.get(number) ?? [] as { comment, review, place } (comment.id)}
    <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id)} {onchanged} />
  {/each}
  {#if composer?.path === file.path && composer.end === number}
    <ReviewsCommentForm
      {projectId}
      path={file.path}
      line={composer.start}
      endLine={composer.end}
      {draftName}
      oncancel={oncancelcomment}
      onadded={onchanged}
    />
  {/if}
{/snippet}

<section id={codeFileElementId(index)} class="scroll-mt-4 rounded-xl border border-base-300 bg-base-100 shadow-sm">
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
        <CodeLines
          lines={file.lines}
          {language}
          {selected}
          onaddcomment={(line) => onaddcomment(file.path, line)}
          onselectline={(line, extend) => onselectline(file.path, line, extend)}
          {belowLine}
        />
        {#each comments.elsewhere as { comment, review, place } (comment.id)}
          <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id)} {onchanged} />
        {/each}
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
