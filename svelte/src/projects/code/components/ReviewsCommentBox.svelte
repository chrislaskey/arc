<!-- A review comment under its line, the code box's full width: who wrote
     it and what it says, then, once its review is sent, the agent's
     answers and the person's replies, and a box to reply, which goes to
     the review's agent. The box glows while an answer is coming. Once the
     person collapsed it, having read every answer, it is one line until
     the next answer, kept on this device. A draft's comment is edited or
     deleted here; a sent one is resolved, or reopened when the Reviews
     panel shows it resolved. `onchanged` is called after each change, so
     the page reads the reviews again. -->
<script>
  import { untrack } from "svelte";
  import { msgid, ngettext, t } from "ttag";
  import {
    reviewsCommentsDelete,
    reviewsCommentsResolve,
    reviewsCommentsUpdate,
    reviewsMessagesCreate,
  } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Button, ErrorMessage, Text, Textarea } from "../../../lib/components/index.js";
  import {
    reviewCommentElementId,
    reviewCommentReadCountGet,
    reviewCommentReadCountUpdate,
    reviewName,
  } from "./reviews.js";

  /**
   * @type {{
   *   comment: import("../../../lib/core/http-api.js").ReviewComment,
   *   review: import("../../../lib/core/http-api.js").Review,
   *   answers?: import("../../../lib/core/http-api.js").ReviewCommentAnswers | null,
   *   onchanged: () => Promise<void> | void,
   * }}
   */
  let { comment, review, answers = null, onchanged } = $props();

  let editing = $state(false);
  let body = $state("");
  let reply = $state("");
  let busy = $state(false);
  let error = $state("");
  // Each box is one comment's, as the lists key them by its id
  let readCount = $state(untrack(() => reviewCommentReadCountGet(comment.id)));
  let opened = $state(false);

  let isDraft = $derived(review.submitted_at === null);
  let name = $derived(reviewName(review));
  let messages = $derived(answers?.messages ?? []);
  let answerCount = $derived(messages.filter((message) => message.from_agent).length);
  let answering = $derived(answers?.answering ?? false);
  let collapsed = $derived(!opened && !answering && answerCount > 0 && answerCount <= readCount);

  function edit() {
    body = comment.body;
    editing = true;
  }

  function collapse() {
    reviewCommentReadCountUpdate(comment.id, answerCount);
    readCount = answerCount;
    opened = false;
  }

  /** @param {() => Promise<unknown>} change */
  async function run(change) {
    busy = true;
    error = "";
    try {
      await change();
      editing = false;
      await onchanged();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }

  /** @param {SubmitEvent} event */
  function save(event) {
    event.preventDefault();
    run(() => reviewsCommentsUpdate(comment.id, body));
  }

  /** @param {SubmitEvent} event */
  async function sendReply(event) {
    event.preventDefault();
    await run(() => reviewsMessagesCreate(review.id, comment.id, reply));
    if (!error) reply = "";
  }

  /** @param {KeyboardEvent} event */
  function replyKeys(event) {
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) sendReply(/** @type {any} */ (event));
  }
</script>

<div
  id={reviewCommentElementId(comment.id)}
  class={[
    "mx-3 my-1.5 scroll-mt-24 rounded-[10px] border border-base-300 bg-base-100 font-sans text-[13px] leading-normal",
    answering && "agent-busy",
  ]}
>
  {#if collapsed}
    <button
      type="button"
      onclick={() => (opened = true)}
      class="flex w-full cursor-pointer items-baseline gap-2.5 px-3.5 py-2 text-left"
    >
      <span class="min-w-0 flex-1 truncate"><span class="font-semibold">{t`You`}</span> {comment.body}</span>
      <Text as="span" tone="muted" class="flex-none text-xs">
        {ngettext(msgid`${answerCount} answer`, `${answerCount} answers`, answerCount)}
      </Text>
    </button>
  {:else if editing}
    <form onsubmit={save} class="flex flex-col gap-2 p-3">
      <Textarea rows={3} bind:value={body} aria-label={t`Comment`} disabled={busy} />
      <ErrorMessage message={error} size="sm" />
      <div class="flex justify-end gap-2">
        <Button size="sm" variant="ghost" onclick={() => (editing = false)} disabled={busy}>{t`Cancel`}</Button>
        <Button size="sm" variant="primary" type="submit" disabled={busy || body.trim() === ""}>{t`Save`}</Button>
      </div>
    </form>
  {:else}
    <div class="flex flex-col gap-2.5 px-3.5 pt-2.5 pb-1">
      <div class="flex flex-col gap-0.5">
        <Text class="text-xs font-semibold">
          {t`You`}
          {#if isDraft}<span class="ml-1.5 font-normal text-base-content/50">{t`Not sent`}</span>{/if}
        </Text>
        <Text class="whitespace-pre-wrap [overflow-wrap:anywhere]">{comment.body}</Text>
      </div>
      {#each messages as message, index (index)}
        <div class="flex flex-col gap-0.5">
          <Text class="text-xs font-semibold">{message.from_agent ? name : t`You`}</Text>
          {#if message.html}
            <!-- The server renders the Markdown with raw HTML left out. -->
            <div class="review-answer-text">{@html message.html}</div>
          {:else}
            <Text class="whitespace-pre-wrap [overflow-wrap:anywhere]">{message.text}</Text>
          {/if}
        </div>
      {/each}
    </div>
    <ErrorMessage message={error} size="sm" class="px-3.5" />
    {#if isDraft}
      <div class="flex items-center justify-end gap-1.5 px-3.5 pt-1 pb-2.5">
        <Button size="xs" variant="ghost" onclick={edit} disabled={busy}>{t`Edit`}</Button>
        <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsDelete(comment.id))} disabled={busy}>{t`Delete`}</Button>
      </div>
    {:else}
      <form onsubmit={sendReply} class="flex flex-col gap-1.5 px-3.5 pt-1.5 pb-2.5">
        {#if !comment.resolved_at}
          <Textarea
            rows={1}
            bind:value={reply}
            onkeydown={replyKeys}
            placeholder={t`Reply…`}
            aria-label={t`Reply`}
            class="min-h-9 resize-y focus:min-h-16"
            disabled={busy}
          />
        {/if}
        <div class="flex items-center gap-1.5">
          <Text as="span" tone="muted" class="mr-auto text-xs">
            {comment.resolved_at ? t`Resolved, in ${name}` : answering ? t`${name} is answering` : t`Replies go to ${name}`}
          </Text>
          {#if comment.resolved_at}
            <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsResolve(comment.id, false))} disabled={busy}>{t`Reopen`}</Button>
          {:else}
            <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsResolve(comment.id, true))} disabled={busy}>{t`Resolve`}</Button>
            {#if answerCount > 0}
              <Button size="xs" variant="ghost" onclick={collapse} disabled={busy || answering}>{t`Collapse`}</Button>
            {/if}
            <Button size="xs" variant="primary" type="submit" disabled={busy || reply.trim() === ""}>{t`Send`}</Button>
          {/if}
        </div>
      </form>
    {/if}
  {/if}
</div>

<style>
  /* The agent's Markdown, as the agent page shows it: readable paragraphs
     and lists, code in a box. */
  .review-answer-text {
    overflow-wrap: anywhere;
  }

  .review-answer-text :global(p + p),
  .review-answer-text :global(ul),
  .review-answer-text :global(ol),
  .review-answer-text :global(pre) {
    margin-top: 0.5rem;
  }

  .review-answer-text :global(ul) {
    list-style: disc;
    padding-left: 1.25rem;
  }

  .review-answer-text :global(ol) {
    list-style: decimal;
    padding-left: 1.25rem;
  }

  .review-answer-text :global(code) {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.9em;
    padding: 0 0.25rem;
    border-radius: 4px;
    background: color-mix(in oklab, var(--color-base-content) 6%, transparent);
  }

  .review-answer-text :global(pre) {
    padding: 0.5rem 0.75rem;
    overflow-x: auto;
    border-radius: 6px;
    background: color-mix(in oklab, var(--color-base-content) 5%, transparent);
  }

  .review-answer-text :global(pre code) {
    padding: 0;
    background: none;
  }
</style>
