<!-- A review comment under its line, the code box's full width: who wrote
     it and what it says. A draft's comment is edited or deleted here; a
     sent one is resolved, or reopened when the Reviews panel shows it
     resolved. `onchanged` is called after each change, so
     the page reads the reviews again. -->
<script>
  import { t } from "ttag";
  import { reviewsCommentsDelete, reviewsCommentsResolve, reviewsCommentsUpdate } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Button, ErrorMessage, Text, Textarea } from "../../../lib/components/index.js";
  import { reviewCommentElementId, reviewName } from "./reviews.js";

  /**
   * @type {{
   *   comment: import("../../../lib/core/http-api.js").ReviewComment,
   *   review: import("../../../lib/core/http-api.js").Review,
   *   onchanged: () => Promise<void> | void,
   * }}
   */
  let { comment, review, onchanged } = $props();

  let editing = $state(false);
  let body = $state("");
  let busy = $state(false);
  let error = $state("");
  let isDraft = $derived(review.submitted_at === null);

  function edit() {
    body = comment.body;
    editing = true;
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
</script>

<div id={reviewCommentElementId(comment.id)} class="mx-2 my-1.5 scroll-mt-24 rounded-[10px] border border-base-300 bg-base-100 font-sans text-[13px] leading-normal">
  {#if editing}
    <form onsubmit={save} class="flex flex-col gap-2 p-3">
      <Textarea rows={3} bind:value={body} aria-label={t`Comment`} disabled={busy} />
      <ErrorMessage message={error} />
      <div class="flex justify-end gap-2">
        <Button size="sm" variant="ghost" onclick={() => (editing = false)} disabled={busy}>{t`Cancel`}</Button>
        <Button size="sm" variant="primary" type="submit" disabled={busy || body.trim() === ""}>{t`Save`}</Button>
      </div>
    </form>
  {:else}
    <div class="flex flex-col gap-1 px-3.5 pt-2.5 pb-1">
      <Text class="text-xs font-semibold">
        {t`You`}
        {#if isDraft}<span class="ml-1.5 font-normal text-base-content/50">{t`Not sent`}</span>{/if}
      </Text>
      <Text class="whitespace-pre-wrap [overflow-wrap:anywhere]">{comment.body}</Text>
    </div>
    <ErrorMessage message={error} size="sm" class="px-3.5" />
    <div class="flex items-center justify-end gap-1.5 px-3.5 pt-1 pb-2.5">
      {#if isDraft}
        <Button size="xs" variant="ghost" onclick={edit} disabled={busy}>{t`Edit`}</Button>
        <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsDelete(comment.id))} disabled={busy}>{t`Delete`}</Button>
      {:else}
        {@const name = reviewName(review)}
        {#if comment.resolved_at}
          <Text as="span" tone="muted" class="mr-auto text-xs">{t`Resolved, in ${name}`}</Text>
          <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsResolve(comment.id, false))} disabled={busy}>{t`Reopen`}</Button>
        {:else}
          <Text as="span" tone="muted" class="mr-auto text-xs">{t`Sent in ${name}`}</Text>
          <Button size="xs" variant="ghost" onclick={() => run(() => reviewsCommentsResolve(comment.id, true))} disabled={busy}>{t`Resolve`}</Button>
        {/if}
      {/if}
    </div>
  {/if}
</div>
