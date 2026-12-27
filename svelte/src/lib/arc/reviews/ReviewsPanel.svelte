<!-- The project's reviews, a rounded section under the files on the right
     of the Code page, newest first: each review's name, "Not sent" for
     the draft and its Submit (its name opens its page, given `reviewHref`), then a row per comment, `prompts.rs:14`,
     which shows the comment in the code, its line as it is now. A review glows while its agent
     is answering one of its comments. A resolved comment's row is struck through;
     it opens the comment again. Given `onclose`, the person's own sent review
     with a comment not yet resolved has Close; `headerActions` go beside the
     panel's title. -->
<script>
  import { t } from "ttag";
  import { Button, Link, Text } from "../../components/index.js";
  import { currentUser } from "../../current_user.svelte.js";
  import { projectsCodeReviewsShowUrl } from "../../routes.js";
  import { fileName, reviewName } from "./reviews.js";

  /**
   * @type {{
   *   projectId: string,
   *   reviews: import("../../core/http-api.js").ReviewWithComments[],
   *   reviewHref?: ((review: import("../../core/http-api.js").Review) => string) | null,
   *   onshowcomment: (comment: import("../../core/http-api.js").ReviewComment) => void,
   *   onsubmit: () => void,
   *   submitting: boolean,
   *   answeringReviewIds: Set<string>,
   *   onclose?: ((review: import("../../core/http-api.js").Review) => void) | null,
   *   closing?: boolean,
   *   headerActions?: import("svelte").Snippet,
   * }}
   */
  let {
    projectId,
    reviews,
    reviewHref = (review) => projectsCodeReviewsShowUrl(projectId, review.id),
    onshowcomment,
    onsubmit,
    submitting,
    answeringReviewIds,
    onclose = null,
    closing = false,
    headerActions,
  } = $props();
</script>

<section class="flex min-h-0 flex-col rounded-xl border border-base-300 bg-base-100 shadow-sm">
  <div class="flex h-11 shrink-0 items-center gap-2 border-b border-base-content/10 px-4">
    <span class="text-sm font-semibold">{t`Reviews`}</span>
    <span class="font-mono text-[11px] text-base-content/50">{reviews.length}</span>
    {#if headerActions}<span class="ml-auto">{@render headerActions()}</span>{/if}
  </div>
  <ul class="flex flex-col gap-1 overflow-y-auto p-2.5">
    {#each reviews as { review, comments, places } (review.id)}
      <li class={["rounded-lg border border-transparent px-2.5 pt-1.5 pb-2", answeringReviewIds.has(review.id) && "agent-busy"]}>
        <div class="flex items-baseline gap-2">
          {#if reviewHref}
            <Link href={reviewHref(review)} class="text-[13px] font-semibold no-underline hover:underline">{reviewName(review)}</Link>
          {:else}
            <span class="text-[13px] font-semibold">{reviewName(review)}</span>
          {/if}
          {#if review.submitted_at === null}
            <Text as="span" tone="muted" class="text-xs">{t`Not sent`}</Text>
            <Button size="xs" variant="primary" class="ml-auto" onclick={onsubmit} disabled={submitting}>{t`Submit`}</Button>
          {:else if onclose && review.user_id === currentUser.value?.id && comments.some((comment) => !comment.resolved_at)}
            <Button
              size="xs"
              variant="ghost"
              class="ml-auto"
              title={t`Resolves its comments and stops its agent`}
              onclick={() => onclose(review)}
              disabled={closing}>{t`Close`}</Button
            >
          {/if}
        </div>
        <ul class="mt-0.5">
          {#each comments as comment (comment.id)}
            {@const { line, end_line } = places.find((place) => place.comment_id === comment.id) ?? comment}
            <li>
              <button
                type="button"
                onclick={() => onshowcomment(comment)}
                title={comment.path}
                class={[
                  "w-full cursor-pointer truncate rounded px-0.5 text-left font-mono text-[11.5px] hover:bg-base-content/5",
                  comment.resolved_at && "text-base-content/35 line-through",
                ]}
              >
                <!-- untranslated: a file name and line number -->
                {fileName(comment.path)}:{end_line > line ? `${line}–${end_line}` : line}
              </button>
            </li>
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
</section>
