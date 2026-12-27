<!-- What a sent review says beyond its comments, at the top of its page:
     the note sent with it, then the messages about the whole review, the
     agent's included, and a box to write one, which goes to the review's
     agent. Messages written on the agent's own page show here too. It
     glows while an answer is coming. `onchanged` is called after a
     message is sent. -->
<script>
  import { t } from "ttag";
  import { reviewsMessagesCreate } from "../../../../lib/core/index.js";
  import { errorMessageOf } from "../../../../lib/error_message.js";
  import { Button, ErrorMessage, Text, Textarea } from "../../../../lib/components/index.js";
  import { reviewName } from "../../../../lib/arc/reviews/reviews.js";

  /**
   * @type {{
   *   review: import("../../../../lib/core/http-api.js").Review,
   *   answers: import("../../../../lib/core/http-api.js").ReviewAnswers | null,
   *   onchanged: () => Promise<void> | void,
   * }}
   */
  let { review, answers, onchanged } = $props();

  let body = $state("");
  let busy = $state(false);
  let error = $state("");
  let name = $derived(reviewName(review));
  let messages = $derived(answers?.general ?? []);
  let answering = $derived(answers?.general_answering ?? false);

  /** @param {SubmitEvent} event */
  async function send(event) {
    event.preventDefault();
    busy = true;
    error = "";
    try {
      await reviewsMessagesCreate(review.id, null, body);
      body = "";
      await onchanged();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }

  /** @param {KeyboardEvent} event */
  function keys(event) {
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) send(/** @type {any} */ (event));
  }
</script>

<section
  class={[
    "flex flex-col gap-2.5 rounded-xl border border-base-300 bg-base-100 px-4 py-3 text-[13px] leading-normal shadow-sm",
    answering && "agent-busy",
  ]}
>
  <div class="flex flex-col gap-0.5">
    <Text class="text-xs font-semibold">{t`You`}</Text>
    {#if review.note}
      <Text class="whitespace-pre-wrap [overflow-wrap:anywhere]">{review.note}</Text>
    {:else}
      <Text tone="muted">{t`No note for the whole review.`}</Text>
    {/if}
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
  <form onsubmit={send} class="flex flex-col gap-1.5 pt-1">
    <Textarea
      rows={1}
      bind:value={body}
      onkeydown={keys}
      placeholder={t`About the whole review…`}
      aria-label={t`Message about the whole review`}
      class="min-h-9 resize-y focus:min-h-16"
      disabled={busy}
    />
    <ErrorMessage message={error} size="sm" />
    <div class="flex items-center gap-2">
      <Text as="span" tone="muted" class="mr-auto text-xs">{t`Not about one line. It goes to ${name}, and shows on its agent's page too.`}</Text>
      <Button size="xs" variant="primary" type="submit" disabled={busy || body.trim() === ""}>{t`Send`}</Button>
    </div>
  </form>
</section>
