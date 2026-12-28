<!-- A plan's file as a page's document, plan.md or another, with its
     reviews as on the Code page: Ask on a hovered line opens a new
     comment's box under it, with Add to review, into the person's draft
     review of the plan. Each comment shows under its line, with the
     agent's answers, Reply, Resolve and Reopen, or Edit and Delete in a
     draft. The draft's Submit bar is under the document. On the right,
     the Reviews panel, whose names open a review's page and whose rows
     open the comment's file at its line,
     with Close, which resolves a sent review's comments and stops its
     agent; a review whose comments are all resolved is closed, listed
     after Show closed. Then `openSections`, when given, as the Open panel. ?comment=<id> in
     the address shows that comment. See docs/suggestions/arc-plans.md. -->
<script>
  import { t } from "ttag";
  import { loaded } from "../../../lib/loaded.svelte.js";
  import { navigateToUrl } from "../../../lib/router.js";
  import { projectsAgentsShowUrl, projectsPlansReviewsShowUrl } from "../../../lib/routes.js";
  import { reviewsAnswersListInPlan, reviewsClose, reviewsListInPlan, reviewsSubmit } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Alert, ErrorMessage, Link, Panel } from "../../../lib/components/index.js";
  import { AGENTS_REFRESH_MS } from "../../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../../lib/arc/repeat_while_visible.js";
  import ReviewsCommentBox from "../../../lib/arc/reviews/ReviewsCommentBox.svelte";
  import ReviewsCommentForm from "../../../lib/arc/reviews/ReviewsCommentForm.svelte";
  import ReviewsPanel from "../../../lib/arc/reviews/ReviewsPanel.svelte";
  import ReviewsSubmitBar from "../../../lib/arc/reviews/ReviewsSubmitBar.svelte";
  import { reviewCommentElementId, reviewName } from "../../../lib/arc/reviews/reviews.js";
  import PlanLines from "./PlanLines.svelte";
  import PlansOpenPanel from "./PlansOpenPanel.svelte";
  import { commentsByLine, planFileUrl } from "./plans.js";

  /**
   * @typedef {Object} Props
   * @property {string} projectId
   * @property {string} plan the plan's folder name
   * @property {string} path the file, from the plan's folder
   * @property {import("../../../lib/core/http-api.js").PlanLine[]} lines
   * @property {import("../../../lib/core/http-api.js").PlanOpenSection[] | null} [openSections] plan.md's open lines, for the Open panel
   */

  /** @type {Props} */
  let { projectId, plan, path, lines, openSections = null } = $props();

  const reviews = loaded(() => reviewsListInPlan(projectId, plan), { table: "app_reviews_comments" });
  const answers = loaded(() => reviewsAnswersListInPlan(projectId, plan), { table: "app_reviews_messages" });

  // The agents' answers come as they write them
  $effect(() => repeatWhileVisible(answers.reload, AGENTS_REFRESH_MS));

  let answersByComment = $derived(
    new Map((answers.value ?? []).flatMap((review) => review.comments.map((comment) => [comment.comment_id, comment]))),
  );
  let answeringReviewIds = $derived(
    new Set(
      (answers.value ?? [])
        .filter((review) => review.general_answering || review.comments.some((comment) => comment.answering))
        .map((review) => review.review_id),
    ),
  );

  /** The line whose new comment's box is open. @type {number | null} */
  let composerLine = $state(null);
  /** A resolved comment shown again from the Reviews panel. @type {string | null} */
  const commentInAddress = new URLSearchParams(window.location.search).get("comment");
  let revealedCommentId = $state(commentInAddress);
  let commentToShow = $state(commentInAddress);

  let byLine = $derived(
    commentsByLine(
      reviews.value ?? [],
      path,
      lines.map((line) => line.number),
      revealedCommentId,
    ),
  );
  let listedReviews = $derived((reviews.value ?? []).filter((listed) => listed.comments.length > 0));
  let closedCount = $derived(listedReviews.filter(isClosed).length);
  let showClosed = $state(false);
  let shownReviews = $derived(showClosed ? listedReviews : listedReviews.filter((listed) => !isClosed(listed)));

  /**
   * Whether the review was sent and its comments are all resolved.
   * @param {import("../../../lib/core/http-api.js").ReviewWithComments} listed
   */
  function isClosed(listed) {
    return listed.review.submitted_at !== null && listed.comments.every((comment) => comment.resolved_at);
  }

  let closing = $state(false);
  let closeError = $state("");

  /** @param {import("../../../lib/core/http-api.js").Review} review */
  async function closeReview(review) {
    closing = true;
    closeError = "";
    try {
      await reviewsClose(review.id);
      await Promise.all([reviews.reload(), answers.reload()]);
    } catch (problem) {
      closeError = errorMessageOf(problem);
    } finally {
      closing = false;
    }
  }
  let draft = $derived(reviews.value?.find((listed) => listed.review.submitted_at === null && listed.comments.length > 0) ?? null);
  let draftName = $derived.by(() => {
    const draft = reviews.value?.find((listed) => listed.review.submitted_at === null);
    if (draft) return reviewName(draft.review);
    const number = Math.max(0, ...(reviews.value ?? []).map((listed) => listed.review.number)) + 1;
    return t`Review ${number}`;
  });

  let submitNote = $state("");
  let submitting = $state(false);
  let submitError = $state("");
  /** The review just sent, to link to its agent. @type {import("../../../lib/core/http-api.js").Review | null} */
  let submitted = $state(null);

  async function submitDraft() {
    if (!draft) return;
    submitting = true;
    submitError = "";
    try {
      const sent = await reviewsSubmit(draft.review.id, submitNote);
      submitted = sent.review;
      submitNote = "";
      await Promise.all([reviews.reload(), answers.reload()]);
    } catch (problem) {
      submitError = errorMessageOf(problem);
    } finally {
      submitting = false;
    }
  }

  async function commentsChanged() {
    composerLine = null;
    await Promise.all([reviews.reload(), answers.reload()]);
  }

  /**
   * Shows the comment: here, scrolled to, or on its file's page.
   * @param {import("../../../lib/core/http-api.js").ReviewComment} comment
   */
  function showComment(comment) {
    if (comment.path !== path) {
      navigateToUrl(`${planFileUrl(projectId, plan, comment.path)}?comment=${encodeURIComponent(comment.id)}`);
      return;
    }
    revealedCommentId = comment.id;
    requestAnimationFrame(() => {
      document.getElementById(reviewCommentElementId(comment.id))?.scrollIntoView({ behavior: "smooth", block: "center" });
    });
  }

  // The address's ?comment=<id>, once the reviews are read
  $effect(() => {
    if (!commentToShow || !reviews.value) return;
    const comment = reviews.value.flatMap((listed) => listed.comments).find((listed) => listed.id === commentToShow);
    commentToShow = null;
    if (comment) showComment(comment);
  });
</script>

{#snippet below(/** @type {import("../../../lib/core/http-api.js").PlanLine} */ line)}
  {#each byLine.get(line.number) ?? [] as { comment, review, place } (comment.id)}
    <ReviewsCommentBox {comment} {review} {place} answers={answersByComment.get(comment.id) ?? null} onchanged={commentsChanged} />
  {/each}
  {#if composerLine === line.number}
    <ReviewsCommentForm
      {projectId}
      {plan}
      {path}
      line={line.number}
      endLine={line.number}
      {draftName}
      oncancel={() => (composerLine = null)}
      onadded={commentsChanged}
    />
  {/if}
{/snippet}

<ErrorMessage message={reviews.error} />
<ErrorMessage message={closeError} />
{#if submitted}
  {@const name = reviewName(submitted)}
  <Alert tone="success" class="mb-3">
    <span>{t`Sent ${name} to its agent. Its answers will show under each comment.`}</span>
    {#if submitted.agent_id}
      <Link href={projectsAgentsShowUrl(projectId, submitted.agent_id)}>{t`Open the agent`}</Link>
    {/if}
  </Alert>
{/if}
<div class="flex items-start gap-6 max-sm:flex-col">
  <article class="flex min-w-0 flex-1 flex-col gap-4">
    <Panel>
      <PlanLines {projectId} {plan} {lines} onask={(line) => (composerLine = line.number)} {below} />
    </Panel>
    {#if draft}
      <ReviewsSubmitBar
        name={reviewName(draft.review)}
        commentCount={draft.comments.length}
        bind:note={submitNote}
        busy={submitting}
        error={submitError}
        onsubmit={submitDraft}
        presetsSection="plans"
      />
    {/if}
  </article>
  <div class="sticky top-4 flex max-h-[calc(100vh-2rem)] w-72 shrink-0 flex-col gap-4 max-sm:static max-sm:order-first max-sm:max-h-none max-sm:w-full">
    {#if listedReviews.length > 0}
      <ReviewsPanel
        {projectId}
        reviews={shownReviews}
        reviewHref={(review) => projectsPlansReviewsShowUrl(projectId, plan, review.id)}
        onshowcomment={showComment}
        onsubmit={submitDraft}
        {submitting}
        {answeringReviewIds}
        onclose={closeReview}
        {closing}
      >
        {#snippet headerActions()}
          {#if closedCount > 0}
            <Link size="sm" class="text-xs" onclick={() => (showClosed = !showClosed)}>
              {showClosed ? t`Hide closed` : t`Show closed (${closedCount})`}
            </Link>
          {/if}
        {/snippet}
      </ReviewsPanel>
    {/if}
    {#if openSections}
      <PlansOpenPanel sections={openSections} />
    {/if}
  </div>
</div>
