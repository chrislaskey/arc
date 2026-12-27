<!-- A review of the project's code, at /projects/:id/code/reviews/:review_id:
     the place to come back to its answers. At the top, for a sent review,
     the note and the messages about the whole review; then each comment,
     its file and line, the 3 lines above it and its own lines as the diff
     shows them now, and the comment with its answers and replies, as on
     the Code page. Show in Code opens the comment there. A draft's page
     has the Submit bar at the bottom, as the Code page does. The answers
     are asked again every 2 seconds while the page is visible
     (core/src/app/reviews_answers.rs). -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import {
    codeChangesList,
    reviewsAnswersGet,
    reviewsGet,
    reviewsSubmit,
  } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { loaded } from "../../../lib/loaded.svelte.js";
  import { pathParams } from "../../../lib/router.js";
  import { projectsAgentsShowUrl, projectsCodeShowUrl } from "../../../lib/routes.js";
  import { AGENTS_REFRESH_MS } from "../../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../../lib/arc/repeat_while_visible.js";
  import CodeLines from "../../../lib/arc/components/CodeLines.svelte";
  import { languageForPath } from "../../../lib/arc/syntax_highlight.js";
  import { Button, ErrorMessage, Link, Panel, Text } from "../../../lib/components/index.js";
  import ProjectsSectionPage from "../../components/ProjectsSectionPage.svelte";
  import ReviewsCommentBox from "../../../lib/arc/reviews/ReviewsCommentBox.svelte";
  import ReviewsSubmitBar from "../../../lib/arc/reviews/ReviewsSubmitBar.svelte";
  import { reviewName } from "../../../lib/arc/reviews/reviews.js";
  import ReviewsGeneralBox from "../../../lib/arc/reviews/ReviewsGeneralBox.svelte";

  /** Lines shown above a comment's own. */
  const LINES_ABOVE = 3;

  const projectId = pathParams().id;
  const reviewId = pathParams().review_id;
  const shown = loaded(() => reviewsGet(reviewId), { table: "app_reviews" });
  const changes = loaded(() => codeChangesList(projectId), { table: "app_projects" });
  const answers = loaded(
    () => (shown.value?.review.submitted_at ? reviewsAnswersGet(reviewId) : Promise.resolve(null)),
    { table: "app_reviews_messages" },
  );

  let isSent = $derived(Boolean(shown.value?.review.submitted_at));

  $effect(() => {
    if (!isSent) return;
    answers.reload();
    return repeatWhileVisible(answers.reload, AGENTS_REFRESH_MS);
  });

  let answersByComment = $derived(new Map((answers.value?.comments ?? []).map((comment) => [comment.comment_id, comment])));

  let note = $state("");
  let submitting = $state(false);
  let submitError = $state("");

  async function changed() {
    await Promise.all([shown.reload(), answers.reload()]);
  }

  async function submit() {
    submitting = true;
    submitError = "";
    try {
      await reviewsSubmit(reviewId, note);
      note = "";
      await changed();
    } catch (problem) {
      submitError = errorMessageOf(problem);
    } finally {
      submitting = false;
    }
  }

  /**
   * The diff's lines of the comment: the few above it and its own, as
   * the Code page shows them now. None when the diff no longer has them.
   * @param {import("../../../lib/core/http-api.js").ReviewComment} comment
   */
  function linesOf(comment) {
    const file = changes.value?.files.find((changed) => changed.path === comment.path);
    if (!file) return [];
    const { line, end_line } = placeOf(comment) ?? comment;
    return file.lines.filter((shown) => shown.new_number !== null && shown.new_number >= line - LINES_ABOVE && shown.new_number <= end_line);
  }

  /**
   * Where the comment's line is now, when the server says.
   * @param {import("../../../lib/core/http-api.js").ReviewComment} comment
   */
  function placeOf(comment) {
    return shown.value?.places.find((place) => place.comment_id === comment.id) ?? null;
  }

  /** @param {import("../../../lib/core/http-api.js").ReviewComment} comment */
  function lineLabel(comment) {
    const { line, end_line } = placeOf(comment) ?? comment;
    return end_line > line ? `${line}–${end_line}` : `${line}`;
  }
</script>

<ProjectsSectionPage
  title={shown.value ? reviewName(shown.value.review) : t`Review`}
  backHref={projectsCodeShowUrl(projectId)}
  description={t`The review's comments with the agent's answers, to come back to. Refreshes every 2 seconds.`}
>
  {#snippet actions()}
    {#if shown.value?.review.agent_id}
      <Button href={projectsAgentsShowUrl(projectId, shown.value.review.agent_id)}>{t`Open the agent`}</Button>
    {/if}
  {/snippet}
  {#snippet children()}
    <ErrorMessage message={shown.error} />
    <ErrorMessage message={answers.error} />
    {#if shown.value}
      {@const { review, comments } = shown.value}
      {@const count = comments.length}
      {@const resolvedCount = comments.filter((comment) => comment.resolved_at).length}
      <div class="mb-2 flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
        <Text tone="muted" size="sm">
          {ngettext(msgid`${count} comment`, `${count} comments`, count)}
          {#if !isSent}· {t`not sent yet`}{:else if count > 0 && resolvedCount === count}· {t`all resolved`}{/if}
        </Text>
      </div>
      <div class="flex max-w-[980px] flex-col gap-4">
        {#if isSent}
          <ReviewsGeneralBox {review} answers={answers.value ?? null} onchanged={changed} />
        {/if}
        {#if comments.length === 0}
          <Panel class="items-center py-10 text-center">
            <Text>{t`No comments in this review.`}</Text>
            <Text tone="muted">{t`Press + on a line of the Code page to comment.`}</Text>
          </Panel>
        {/if}
        {#each comments as comment (comment.id)}
          {@const lines = linesOf(comment)}
          <section class="rounded-xl border border-base-300 bg-base-100 shadow-sm">
            <div class="flex h-10 items-center gap-3 px-4 font-mono text-xs font-semibold">
              <!-- untranslated: a file's path and line numbers -->
              <span class="min-w-0 truncate">{comment.path}:{lineLabel(comment)}</span>
              {#if comment.resolved_at}<Text as="span" tone="muted" class="font-sans text-xs font-normal">{t`Resolved`}</Text>{/if}
              <Link href={projectsCodeShowUrl(projectId, { comment: comment.id })} size="sm" class="ml-auto font-sans font-normal">{t`Show in Code`}</Link>
            </div>
            <div class="border-t border-base-content/10 pt-2">
              {#if lines.length > 0}
                <CodeLines {lines} language={languageForPath(comment.path)} {belowLine} />
              {:else}
                <Text tone="muted" size="sm" class="px-4 pb-1 font-mono text-[11px] whitespace-pre">{comment.line_text}</Text>
              {/if}
              {#snippet belowLine(/** @type {number} */ number)}
                {#if number === (placeOf(comment)?.end_line ?? comment.end_line)}
                  <ReviewsCommentBox {comment} {review} place={placeOf(comment)} answers={answersByComment.get(comment.id)} onchanged={changed} />
                {/if}
              {/snippet}
              {#if lines.length === 0}
                <ReviewsCommentBox {comment} {review} place={placeOf(comment)} answers={answersByComment.get(comment.id)} onchanged={changed} />
              {/if}
            </div>
          </section>
        {/each}
        {#if !isSent && comments.length > 0}
          <ReviewsSubmitBar
            name={reviewName(review)}
            commentCount={comments.length}
            bind:note
            busy={submitting}
            error={submitError}
            onsubmit={submit}
          />
        {/if}
      </div>
    {/if}
  {/snippet}
</ProjectsSectionPage>
