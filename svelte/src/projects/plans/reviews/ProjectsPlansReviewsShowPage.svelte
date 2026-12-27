<!-- A review of a plan, at /projects/:id/plans/:plan/reviews/:review_id,
     as a review's page on the Code page: the place to come back to its
     answers. At the top, for a sent review, the note and the messages
     about the whole review; then each comment, its file and line, the
     line's text as the file has it now, and the comment with its answers
     and replies. Show in the plan opens the comment's file at it. Close
     resolves its comments and stops its agent. A draft's page has the
     Submit bar at the bottom. The answers are asked again every 2 seconds
     while the page is visible (core/src/app/reviews_answers.rs). -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { reviewsAnswersGet, reviewsClose, reviewsGet, reviewsSubmit } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { loaded } from "../../../lib/loaded.svelte.js";
  import { pathParams } from "../../../lib/router.js";
  import { currentUser } from "../../../lib/current_user.svelte.js";
  import { projectsAgentsShowUrl, projectsPlansShowUrl } from "../../../lib/routes.js";
  import { AGENTS_REFRESH_MS } from "../../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../../lib/arc/repeat_while_visible.js";
  import { Button, ErrorMessage, Link, Panel, Text } from "../../../lib/components/index.js";
  import ProjectsSectionPage from "../../components/ProjectsSectionPage.svelte";
  import ReviewsCommentBox from "../../../lib/arc/reviews/ReviewsCommentBox.svelte";
  import ReviewsGeneralBox from "../../../lib/arc/reviews/ReviewsGeneralBox.svelte";
  import ReviewsSubmitBar from "../../../lib/arc/reviews/ReviewsSubmitBar.svelte";
  import { reviewName } from "../../../lib/arc/reviews/reviews.js";
  import { planFileUrl } from "../components/plans.js";

  const projectId = pathParams().id;
  const plan = pathParams().plan;
  const reviewId = pathParams().review_id;
  const shown = loaded(() => reviewsGet(reviewId), { table: "app_reviews" });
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
  let canClose = $derived(
    Boolean(
      shown.value &&
        isSent &&
        shown.value.review.user_id === currentUser.value?.id &&
        shown.value.comments.some((comment) => !comment.resolved_at),
    ),
  );

  let note = $state("");
  let busy = $state(false);
  let error = $state("");

  async function changed() {
    await Promise.all([shown.reload(), answers.reload()]);
  }

  /** @param {() => Promise<unknown>} action */
  async function run(action) {
    busy = true;
    error = "";
    try {
      await action();
      await changed();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }

  async function submit() {
    await run(() => reviewsSubmit(reviewId, note));
    if (!error) note = "";
  }

  /**
   * Where the comment's line is now, when the server says.
   * @param {import("../../../lib/core/http-api.js").ReviewComment} comment
   */
  function placeOf(comment) {
    return shown.value?.places.find((place) => place.comment_id === comment.id) ?? null;
  }
</script>

<ProjectsSectionPage
  title={shown.value ? reviewName(shown.value.review) : t`Review`}
  backHref={projectsPlansShowUrl(projectId, plan)}
  description={t`The review's comments with the agent's answers, to come back to. Refreshes every 2 seconds.`}
>
  {#snippet actions()}
    {#if canClose}
      <Button variant="ghost" title={t`Resolves its comments and stops its agent`} disabled={busy} onclick={() => run(() => reviewsClose(reviewId))}>{t`Close`}</Button>
    {/if}
    {#if shown.value?.review.agent_id}
      <Button href={projectsAgentsShowUrl(projectId, shown.value.review.agent_id)}>{t`Open the agent`}</Button>
    {/if}
  {/snippet}
  {#snippet children()}
    <ErrorMessage message={shown.error} />
    <ErrorMessage message={answers.error} />
    <ErrorMessage message={error} />
    {#if shown.value}
      {@const { review, comments } = shown.value}
      {@const count = comments.length}
      {@const resolvedCount = comments.filter((comment) => comment.resolved_at).length}
      <div class="mb-2">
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
            <Text tone="muted">{t`Press Ask on a line of the plan to comment.`}</Text>
          </Panel>
        {/if}
        {#each comments as comment (comment.id)}
          {@const place = placeOf(comment)}
          {@const line = place?.line ?? comment.line}
          <section class="rounded-xl border border-base-300 bg-base-100 shadow-sm">
            <div class="flex h-10 items-center gap-3 px-4 font-mono text-xs font-semibold">
              <!-- untranslated: a file's path and line number -->
              <span class="min-w-0 truncate">{comment.path}:{line}</span>
              {#if comment.resolved_at}<Text as="span" tone="muted" class="font-sans text-xs font-normal">{t`Resolved`}</Text>{/if}
              <Link
                href={`${planFileUrl(projectId, plan, comment.path)}?comment=${encodeURIComponent(comment.id)}`}
                size="sm"
                class="ml-auto font-sans font-normal">{t`Show in the plan`}</Link
              >
            </div>
            <div class="border-t border-base-content/10 pt-2">
              <!-- untranslated: the line as its file has it -->
              <Text tone="muted" size="sm" class="px-4 pb-1 font-mono text-[11px] whitespace-pre-wrap">{place?.state === "changed" ? place.line_text : comment.line_text}</Text>
              <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id)} onchanged={changed} />
            </div>
          </section>
        {/each}
        {#if !isSent && comments.length > 0}
          <ReviewsSubmitBar
            name={reviewName(review)}
            commentCount={comments.length}
            bind:note
            {busy}
            {error}
            onsubmit={submit}
            presetsSection="plans"
          />
        {/if}
      </div>
    {/if}
  {/snippet}
</ProjectsSectionPage>
