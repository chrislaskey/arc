<!-- The project's code, at /projects/:id/code: what its worktree changed
     against its base branch, commits and uncommitted changes alike, read
     on the server's disk (core/src/app/code_changes.rs). Beside the
     title, the Git menu; above the code, the git status line. Each
     file's code, with a change in a Rust or Elixir function shown as the
     whole function. The files panel is on the right, and can be hidden;
     on a phone it is above the code. A line's + opens a new review comment
     under it, after its number selects it, or a range with shift-click;
     the comments show under their lines, and the Reviews panel, under
     the files, lists them (core/src/app/reviews.rs). The size of the
     code's text is a choice of this device (components/code_view.js),
     beside the count of changed files. A merged or closed
     project has no worktree, so its page says so instead. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { pathParams } from "../../lib/router.js";
  import { codeChangesList, reviewsAnswersList, reviewsList, reviewsSubmit } from "../../lib/core/index.js";
  import { AGENTS_REFRESH_MS } from "../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { projectsAgentsShowUrl, projectsShowUrl } from "../../lib/routes.js";
  import { currentProject } from "../../lib/arc/current_project.svelte.js";
  import { Alert, ErrorMessage, Icon, Link, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import CodeFile from "./components/CodeFile.svelte";
  import CodeFilesPanel from "./components/CodeFilesPanel.svelte";
  import GitMenu from "./components/GitMenu.svelte";
  import GitStatusLine from "./components/GitStatusLine.svelte";
  import ReviewsPanel from "../../lib/arc/reviews/ReviewsPanel.svelte";
  import ReviewsSubmitBar from "../../lib/arc/reviews/ReviewsSubmitBar.svelte";
  import { reviewCommentElementId, reviewName } from "../../lib/arc/reviews/reviews.js";
  import { fileTreeBuild, fileTreeFiles } from "../../lib/arc/file_tree.js";
  import ChoiceMenu from "../../lib/arc/components/ChoiceMenu.svelte";
  import MenuChoice from "../../lib/arc/components/MenuChoice.svelte";
  import { codeFontSizes, codeViewGet, codeViewUpdate } from "./components/code_view.js";

  const projectId = pathParams().id;
  const view = $state(codeViewGet());
  $effect(() => codeViewUpdate($state.snapshot(view)));
  let codeSize = $derived(codeFontSizes().find((size) => size.value === view.fontSize) ?? codeFontSizes()[1]);
  const changes = loaded(() => codeChangesList(projectId), { table: "app_projects" });
  const reviews = loaded(() => reviewsList(projectId), { table: "app_reviews_comments" });
  const answers = loaded(() => reviewsAnswersList(projectId), { table: "app_reviews_messages" });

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

  /** @typedef {{ path: string, start: number, end: number }} LineRange */
  /**
   * The lines selected by their numbers, and the line a range started at.
   * @type {(LineRange & { from: number }) | null}
   */
  let selection = $state(null);
  /** @type {LineRange | null} */
  let composer = $state(null);
  /** @type {{ path: string, commentId: string } | null} */
  let revealed = $state(null);

  let draft = $derived(reviews.value?.find((listed) => listed.review.submitted_at === null && listed.comments.length > 0) ?? null);
  let submitNote = $state("");
  let submitting = $state(false);
  let submitError = $state("");
  /**
   * The review just sent, to link to its agent.
   * @type {import("../../lib/core/http-api.js").Review | null}
   */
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

  // A review's page links here with ?comment=<id>, to show that comment
  let commentToShow = $state(new URLSearchParams(window.location.search).get("comment"));
  $effect(() => {
    if (!commentToShow || !changes.value || !reviews.value) return;
    const comment = reviews.value.flatMap((listed) => listed.comments).find((listed) => listed.id === commentToShow);
    commentToShow = null;
    if (comment) showComment(comment);
  });

  let shownReviews = $derived((reviews.value ?? []).filter((listed) => listed.comments.length > 0));
  let draftName = $derived.by(() => {
    const draft = reviews.value?.find((listed) => listed.review.submitted_at === null);
    if (draft) return reviewName(draft.review);
    const number = Math.max(0, ...(reviews.value ?? []).map((listed) => listed.review.number)) + 1;
    return t`Review ${number}`;
  });

  /**
   * @param {string} path
   * @param {number} line
   * @param {boolean} extend
   */
  function selectLine(path, line, extend) {
    if (extend && selection?.path === path) {
      const from = selection.from;
      selection = { path, from, start: Math.min(from, line), end: Math.max(from, line) };
    } else if (selection?.path === path && selection.start === line && selection.end === line) {
      selection = null;
    } else {
      selection = { path, from: line, start: line, end: line };
    }
  }

  /**
   * A new comment on the line, or on the selection when the line is in it.
   * @param {string} path
   * @param {number} line
   */
  function addComment(path, line) {
    const inSelection = selection?.path === path && line >= selection.start && line <= selection.end;
    composer = inSelection && selection ? { path, start: selection.start, end: selection.end } : { path, start: line, end: line };
  }

  async function commentsChanged() {
    composer = null;
    selection = null;
    await Promise.all([reviews.reload(), answers.reload()]);
  }

  /** @param {import("../../lib/core/http-api.js").ReviewComment} comment */
  function showComment(comment) {
    filesOpen = true;
    revealed = { path: comment.path, commentId: comment.id };
    requestAnimationFrame(() => {
      document.getElementById(reviewCommentElementId(comment.id))?.scrollIntoView({ behavior: "smooth", block: "center" });
    });
  }

  let filesOpen = $state(true);
  /** What the last commit or rebase did. */
  let gitMessage = $state("");
  /**
   * The project as a merge or a close left it.
   * @type {import("../../lib/core/http-api.js").Project | null}
   */
  let finishedProject = $state(null);

  /** @param {string} message */
  async function gitChanged(message) {
    gitMessage = message;
    await changes.reload();
  }

  /**
   * The files in the order of the files panel's tree, so its files and
   * the code read in the same order.
   * @param {import("../../lib/core/http-api.js").FileChange[]} files
   */
  function filesInTreeOrder(files) {
    return fileTreeFiles(fileTreeBuild(files, (file) => file.path)).map((node) => node.item);
  }

  /** @param {import("../../lib/core/http-api.js").Project} project */
  function gitFinished(project) {
    gitMessage = "";
    finishedProject = project;
    currentProject.value = project;
  }
</script>

<ProjectsSectionPage
  class="max-w-[1280px]"
  title={t`Code`}
  backHref={projectsShowUrl(pathParams().id)}
  description={t`What the project's branch changed against its base branch, commits and uncommitted changes alike. A comment on a line starts a review.`}
>
  {#snippet actions()}
    {#if changes.value?.git && !finishedProject}
      <GitMenu
        {projectId}
        git={changes.value.git}
        baseBranch={changes.value.base_branch}
        onchanged={gitChanged}
        onfinished={gitFinished}
      />
    {/if}
  {/snippet}
  {#snippet children(loadedProject)}
    {@const project = finishedProject ?? loadedProject}
    {@const baseBranch = project.base_branch}
    {@const branch = project.branch}
    {#if project.status === "merged"}
      <Panel class="items-center py-10 text-center">
        <Text>{t`This project was merged into ${baseBranch}.`}</Text>
        <Text tone="muted">{t`Its worktree was removed and its branch deleted, so it has no changes to show.`}</Text>
      </Panel>
    {:else if project.status === "closed"}
      <Panel class="items-center py-10 text-center">
        <Text>{t`This project was turned into a branch.`}</Text>
        <Text tone="muted">{t`Its worktree was removed and the branch ${branch} kept, so it has no changes to show.`}</Text>
      </Panel>
    {:else}
      <ErrorMessage message={changes.error} />
      {#if gitMessage}
        <Alert tone="success" class="mb-3">{gitMessage}</Alert>
      {/if}
      {#if changes.loading}
        <Text tone="muted">{t`Reading the changes…`}</Text>
      {:else if changes.value}
        {@const files = filesInTreeOrder(changes.value.files)}
        <div class="mb-2 flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          {#if changes.value.git}<GitStatusLine git={changes.value.git} />{/if}
          {#if files.length > 0}
            <div class="flex items-center gap-1">
              <Text tone="muted" size="sm">
                {ngettext(
                  msgid`${files.length} changed file against ${baseBranch}`,
                  `${files.length} changed files against ${baseBranch}`,
                  files.length,
                )}
              </Text>
              <ChoiceMenu icon="lucide-a-large-small" caret={false} title={t`The size of the code's text`} class="btn btn-ghost btn-sm btn-square">
                {#snippet children({ close })}
                  {#each codeFontSizes() as size (size.value)}
                    <MenuChoice
                      label={size.label}
                      explanation={size.value === view.fontSize ? t`The current size.` : t`Makes the code's text this size.`}
                      onclick={() => {
                        view.fontSize = /** @type {typeof view.fontSize} */ (size.value);
                        close();
                      }}
                    />
                  {/each}
                {/snippet}
              </ChoiceMenu>
            </div>
          {/if}
        </div>
        {#if files.length === 0}
          <Panel class="items-center py-10 text-center">
            <Text>{t`No changes yet.`}</Text>
            <Text tone="muted">{t`This branch has nothing new against ${baseBranch}.`}</Text>
          </Panel>
        {:else}
          <ErrorMessage message={reviews.error} />
          {#if submitted}
            {@const name = reviewName(submitted)}
            <Alert tone="success" class="mb-3">
              <span>{t`Sent ${name} to its agent. Its answers will show under each comment.`}</span>
              {#if submitted.agent_id}
                <Link href={projectsAgentsShowUrl(projectId, submitted.agent_id)}>{t`Open the agent`}</Link>
              {/if}
            </Alert>
          {/if}
          <div class="flex items-start gap-4 max-sm:flex-col">
            <div class="flex w-full min-w-0 flex-1 flex-col gap-4">
              {#each files as file, index (file.path)}
                <CodeFile
                  {file}
                  {index}
                  {projectId}
                  reviews={reviews.value ?? []}
                  {answersByComment}
                  {draftName}
                  {selection}
                  {composer}
                  {revealed}
                  onaddcomment={addComment}
                  onselectline={selectLine}
                  oncancelcomment={() => (composer = null)}
                  onchanged={commentsChanged}
                  fontSize={codeSize.fontSize}
                  lineHeight={codeSize.lineHeight}
                />
              {/each}
              {#if draft}
                <ReviewsSubmitBar
                  name={reviewName(draft.review)}
                  commentCount={draft.comments.length}
                  bind:note={submitNote}
                  busy={submitting}
                  error={submitError}
                  onsubmit={submitDraft}
                />
              {/if}
            </div>
            {#if filesOpen}
              <div
                class="sticky top-4 flex max-h-[calc(100vh-2rem)] w-72 shrink-0 flex-col gap-4 max-sm:static max-sm:order-first max-sm:max-h-none max-sm:w-full"
              >
                <CodeFilesPanel {files} onclose={() => (filesOpen = false)} />
                {#if shownReviews.length > 0}
                  <ReviewsPanel
                    {projectId}
                    reviews={shownReviews}
                    onshowcomment={showComment}
                    onsubmit={submitDraft}
                    {submitting}
                    {answeringReviewIds}
                  />
                {/if}
              </div>
            {:else}
              <button
                type="button"
                onclick={() => (filesOpen = true)}
                title={t`Show the files`}
                aria-label={t`Show the files`}
                class="sticky top-4 flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-xl border border-base-300 bg-base-100 text-base-content/60 shadow-sm hover:text-base-content max-sm:static max-sm:order-first"
              >
                <Icon name="hero-chevron-double-left-micro" class="size-4" />
              </button>
            {/if}
          </div>
        {/if}
      {/if}
    {/if}
  {/snippet}
</ProjectsSectionPage>
