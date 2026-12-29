<!-- One changed file of the Code page, a rounded section, as Code
     Reviewer's ledger shows a file: a header with its
     status, path and line counts, which opens and closes it, then its
     lines with syntax colours. Each line of the new side takes a review
     comment (its +), and shows the comments on it under it; a comment
     whose line the file no longer shows comes after the lines.
     `revealed` opens the file to show a comment in it, a resolved one
     included. A Markdown file's header has a choice of Raw, its lines,
     or HTML, the new version of each stretch of lines as core rendered
     it, its added blocks marked with a bar; under the HTML come the
     file's comments. Its header's Whole file asks the server for every
     line of the file (core's `code_changes::get`), read again each time
     the page reloads its changes; Changes goes back to the changed lines
     alone. `fontSize` and `lineHeight` size the code. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { codeChangesGet } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { ErrorMessage, Icon, Text } from "../../../lib/components/index.js";
  import CodeLines from "../../../lib/arc/components/CodeLines.svelte";
  import SegmentedControl from "../../../lib/arc/components/SegmentedControl.svelte";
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
   * @property {number} fontSize the code's text size, in pixels
   * @property {number} lineHeight the code's line height, in pixels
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
    fontSize,
    lineHeight,
  } = $props();

  let open = $state(true);
  let wholeView = $state(false);
  /** @type {import("../../../lib/core/http-api.js").FileChange | null} */
  let wholeFile = $state(null);
  let wholeError = $state("");

  // The page's reload of its changes gives a new `file`, so the whole file is read again
  $effect(() => {
    if (!wholeView) return;
    const path = file.path;
    void file.lines;
    let outdated = false;
    wholeError = "";
    codeChangesGet(projectId, path)
      .then((got) => {
        if (!outdated) wholeFile = got;
      })
      .catch((problem) => {
        if (!outdated) wholeError = errorMessageOf(problem);
      });
    return () => {
      outdated = true;
    };
  });

  /** The file as shown: every line of it in Whole file, once read, or its changes. */
  let shownFile = $derived(wholeView && wholeFile?.path === file.path ? wholeFile : file);
  let wholeLoading = $derived(wholeView && shownFile === file && !wholeError);
  let wholeViewOptions = $derived([
    { value: "changes", label: t`Changed lines` },
    { value: "whole", label: t`Whole file` },
  ]);

  let markdownView = $state(/** @type {"raw" | "html"} */ ("raw"));
  let canShowHtml = $derived(shownFile.html_hunks.length > 0);
  let showHtml = $derived(canShowHtml && markdownView === "html");
  let markdownViewOptions = $derived([
    { value: "raw", label: t`Raw` },
    // untranslated: the name of a format
    { value: "html", label: "HTML" },
  ]);
  let language = $derived(languageForPath(file.path));
  let shownLines = $derived(new Set(shownFile.lines.map((line) => line.new_number).filter((number) => number !== null)));
  let comments = $derived(commentsInFile(reviews, file.path, shownLines, revealed?.commentId ?? null));
  let selected = $derived(selection?.path === file.path ? selection : null);

  $effect(() => {
    if (revealed?.path === file.path) {
      open = true;
      markdownView = "raw";
    }
  });

  /** The file's comments in line order, then those on lines it doesn't show. */
  let allComments = $derived([
    ...[...comments.byLine.entries()].sort(([a], [b]) => a - b).flatMap(([, placed]) => placed),
    ...comments.elsewhere,
  ]);

  /**
   * The rendered Markdown's links point into the repository, not at a
   * page of Arc, so a click on one does nothing.
   * @param {MouseEvent} event
   */
  function keepLinksFromNavigating(event) {
    if (event.target instanceof Element && event.target.closest("a")) event.preventDefault();
  }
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
  <div class="flex h-11 items-center gap-3 pr-4">
    <button
      type="button"
      onclick={() => (open = !open)}
      aria-expanded={open}
      class="flex h-full min-w-0 flex-1 cursor-pointer items-center gap-3 pl-4 text-left"
    >
      <Icon name={open ? "hero-chevron-down-micro" : "hero-chevron-right-micro"} class="size-4 shrink-0 text-base-content/50" />
      <span class={["size-2.5 shrink-0 rounded-full", CHANGE_STYLES[file.status].dot]} title={changeLabel(file.status)}></span>
      <span class="min-w-0 truncate font-mono text-xs font-semibold">{file.path}</span>
      {#if file.previous_path}
        <span class="min-w-0 truncate font-mono text-[11px] text-base-content/50">← {file.previous_path}</span>
      {/if}
      <LineCounts added={file.added_line_count} removed={file.removed_line_count} class="ml-auto" />
    </button>
    {#if !file.is_binary}
      <SegmentedControl
        value={wholeView ? "whole" : "changes"}
        options={wholeViewOptions}
        title={t`Show the changed lines, or every line of the file`}
        onchange={(value) => {
          wholeView = value === "whole";
          open = true;
        }}
        class="shrink-0"
      />
    {/if}
    {#if canShowHtml}
      <SegmentedControl
        value={markdownView}
        options={markdownViewOptions}
        title={t`Show the file's lines, or its Markdown as HTML`}
        onchange={(value) => {
          markdownView = /** @type {"raw" | "html"} */ (value);
          open = true;
        }}
        class="shrink-0"
      />
    {/if}
  </div>

  {#if open}
    <div class="border-t border-base-content/10 pt-2">
      {#if file.is_binary}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">{t`The contents of a binary file are not shown.`}</Text>
      {:else if wholeError}
        <ErrorMessage message={wholeError} class="mx-4 mb-3" />
      {:else if wholeLoading}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">{t`Reading the whole file…`}</Text>
      {:else if shownFile.lines.length === 0}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">
          {wholeView ? t`The file is empty.` : t`No lines changed.`}
        </Text>
      {:else if showHtml}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="px-4 pb-3" onclick={keepLinksFromNavigating}>
          {#each shownFile.html_hunks as html, hunkIndex (hunkIndex)}
            {#if hunkIndex > 0}<div class="my-2 select-none text-base-content/35">⋯</div>{/if}
            <div class="markdown-html" style:font-size="{fontSize * (13 / 11)}px">{@html html}</div>
          {/each}
        </div>
        {#each allComments as { comment, review, place } (comment.id)}
          <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id)} {onchanged} />
        {/each}
      {:else}
        <CodeLines
          lines={shownFile.lines}
          {language}
          {fontSize}
          {lineHeight}
          {selected}
          onaddcomment={(line) => onaddcomment(file.path, line)}
          onselectline={(line, extend) => onselectline(file.path, line, extend)}
          {belowLine}
        />
        {#each comments.elsewhere as { comment, review, place } (comment.id)}
          <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id)} {onchanged} />
        {/each}
      {/if}
      {#if shownFile.omitted_line_count > 0 && !wholeLoading}
        {@const omitted = shownFile.omitted_line_count}
        <Text tone="muted" size="sm" class="px-4 pb-3 font-mono text-[11px]">
          {ngettext(msgid`${omitted} more line is not shown.`, `${omitted} more lines are not shown.`, omitted)}
        </Text>
      {/if}
    </div>
  {/if}
</section>

<style>
  /* Rendered Markdown, from Code Reviewer's reviews/styles.css. */
  .markdown-html {
    --added-gutter: 2rem;
    --added-bar-left: 0.5rem;
    --added-bar-width: 4px;
    position: relative;
    padding-left: var(--added-gutter);
    line-height: 1.55;
    overflow-wrap: anywhere;
  }

  .markdown-html :global(> * + *) {
    margin-top: 0.75rem;
  }

  /* A block that holds added lines, drawn with a bar in the gutter. */
  .markdown-html :global([data-added]) {
    position: relative;
  }

  .markdown-html :global([data-added]::before) {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--added-bar-left) - var(--added-gutter));
    width: var(--added-bar-width);
    background: color-mix(in oklab, var(--color-success) 60%, transparent);
  }

  .markdown-html :global(li[data-added]::before) {
    left: calc(var(--added-bar-left) - var(--added-gutter) - 1.5rem);
  }

  .markdown-html :global(li li[data-added]::before) {
    left: calc(var(--added-bar-left) - var(--added-gutter) - 3rem);
  }

  .markdown-html :global(li li li[data-added]::before) {
    left: calc(var(--added-bar-left) - var(--added-gutter) - 4.5rem);
  }

  /* A table scrolls sideways and would clip the gutter, so its rows carry the bar. */
  .markdown-html :global(:is(table, tr)[data-added]::before) {
    content: none;
  }

  .markdown-html :global(table[data-added] tr > :first-child),
  .markdown-html :global(tr[data-added] > :first-child) {
    box-shadow: inset var(--added-bar-width) 0 0 color-mix(in oklab, var(--color-success) 60%, transparent);
  }

  .markdown-html :global(:is(h1, h2, h3, h4, h5, h6)) {
    font-weight: 600;
    line-height: 1.25;
    margin-top: 1.25rem;
  }

  .markdown-html :global(:is(h1, h2)) {
    padding-bottom: 0.3em;
    border-bottom: 1px solid color-mix(in oklab, var(--color-base-content) 15%, transparent);
  }

  .markdown-html :global(h1) {
    font-size: 1.6em;
  }

  .markdown-html :global(h2) {
    font-size: 1.3em;
  }

  .markdown-html :global(h3) {
    font-size: 1.1em;
  }

  .markdown-html :global(a) {
    color: var(--color-primary);
    text-decoration: underline;
  }

  .markdown-html :global(:is(ul, ol)) {
    padding-left: 1.5rem;
  }

  .markdown-html :global(ul) {
    list-style: disc;
  }

  .markdown-html :global(ol) {
    list-style: decimal;
  }

  .markdown-html :global(li + li) {
    margin-top: 0.25rem;
  }

  .markdown-html :global(li.task-list-item) {
    list-style: none;
    margin-left: -1.25rem;
  }

  .markdown-html :global(li.task-list-item input) {
    margin-right: 0.4rem;
  }

  .markdown-html :global(blockquote) {
    padding-left: 1rem;
    border-left: 3px solid color-mix(in oklab, var(--color-base-content) 25%, transparent);
    color: color-mix(in oklab, var(--color-base-content) 70%, transparent);
  }

  .markdown-html :global(code) {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.9em;
    padding: 0.15em 0.35em;
    border-radius: 4px;
    background: color-mix(in oklab, var(--color-base-content) 10%, transparent);
  }

  .markdown-html :global(pre) {
    padding: 0.75rem;
    border-radius: 6px;
    background: color-mix(in oklab, var(--color-base-content) 7%, transparent);
  }

  .markdown-html :global(pre code) {
    display: block;
    overflow-x: auto;
    padding: 0;
    background: none;
  }

  .markdown-html :global(table) {
    display: block;
    max-width: 100%;
    overflow-x: auto;
    border-collapse: collapse;
  }

  .markdown-html :global(:is(th, td)) {
    padding: 0.3rem 0.75rem;
    border: 1px solid color-mix(in oklab, var(--color-base-content) 20%, transparent);
  }

  .markdown-html :global(th) {
    font-weight: 600;
    background: color-mix(in oklab, var(--color-base-content) 6%, transparent);
  }

  .markdown-html :global(hr) {
    border-color: color-mix(in oklab, var(--color-base-content) 20%, transparent);
  }

  .markdown-html :global(img) {
    max-width: 100%;
  }

  .markdown-html :global(del) {
    opacity: 0.7;
  }
</style>
