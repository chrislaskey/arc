<!-- The Code page's Git menu, from Code Reviewer's, also the project
     page's Actions menu: with uncommitted
     changes, their counts and Commit; when clean, Rebase onto and Merge
     into the base branch, and Turn into branch. Each asks first in a
     ConfirmDialog, which shows git's refusal if there is one. Merge and
     Turn into branch end the project: its worktree is removed and its
     agents are stopped. When the worktree's folder is gone, as when it
     was removed outside Arc, git can't run, so the menu says so and
     offers Close in Arc only: the server's close, which then only has
     git forget the worktree. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { projectsClose, projectsCommitsCreate, projectsMerge, projectsRebasesCreate } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { ConfirmDialog, Label, Text, Textarea } from "../../../lib/components/index.js";
  import ChoiceMenu from "../../../lib/arc/components/ChoiceMenu.svelte";
  import MenuChoice from "../../../lib/arc/components/MenuChoice.svelte";

  /**
   * @typedef {import("../../../lib/core/http-api.js").Project} Project
   * @typedef {Object} Props
   * @property {string} projectId
   * @property {string} [label] the menu's name, Git unless given
   * @property {import("../../../lib/core/http-api.js").GitStatus | null} git null when the worktree is missing
   * @property {{name: string, path: string} | null} [missingWorktree] the project's name and worktree path, when its folder is gone
   * @property {string} baseBranch
   * @property {(message: string) => void} onchanged after a commit or a rebase, with what it did
   * @property {(project: Project) => void} onfinished after a merge or a close, with the project as it now is
   */

  /** @type {Props} */
  let { projectId, label = t`Git`, git, missingWorktree = null, baseBranch, onchanged, onfinished } = $props();

  /** `3 unstaged changes`, for the most important kind of change. */
  let summary = $derived.by(() => {
    if (!git) return t`worktree missing`;
    const key = git.most_important_change;
    if (key === "conflicted") return ngettext(msgid`${git.conflicted} conflicted file`, `${git.conflicted} conflicted files`, git.conflicted);
    if (key === "unstaged") return ngettext(msgid`${git.unstaged} unstaged change`, `${git.unstaged} unstaged changes`, git.unstaged);
    if (key === "untracked") return ngettext(msgid`${git.untracked} untracked file`, `${git.untracked} untracked files`, git.untracked);
    if (key === "staged") return ngettext(msgid`${git.staged} staged change`, `${git.staged} staged changes`, git.staged);
    return t`no changes`;
  });
  let branch = $derived(git?.branch ?? (git?.commit ? t`detached at ${git.commit}` : ""));

  let changeCounts = $derived([
    [t`Conflicted`, git?.conflicted ?? 0],
    [t`Unstaged`, git?.unstaged ?? 0],
    [t`Untracked`, git?.untracked ?? 0],
    [t`Staged`, git?.staged ?? 0],
  ]);

  /**
   * The action waiting for confirmation.
   * @type {{ title: string, body: string, confirmLabel: string, variant: "primary" | "danger", withMessage: boolean, run: (values: FormData) => Promise<void> } | null}
   */
  let pending = $state(null);
  let busy = $state(false);
  let error = $state("");

  /** @param {NonNullable<typeof pending>} action */
  function ask(action) {
    error = "";
    pending = action;
  }

  /** @param {FormData} values */
  async function confirmThenRun(values) {
    if (!pending) return;
    busy = true;
    error = "";
    try {
      await pending.run(values);
      pending = null;
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }

  function askToCommit() {
    ask({
      title: t`Commit the changes of ${branch}?`,
      body: t`This commits every change in the worktree: ${summary}.`,
      confirmLabel: t`Commit`,
      variant: "primary",
      withMessage: true,
      run: async (values) => {
        const created = await projectsCommitsCreate(projectId, { message: String(values.get("message") ?? "") });
        const commit = created.commit;
        onchanged(t`Committed ${commit}.`);
      },
    });
  }

  function askToRebase() {
    ask({
      title: t`Rebase ${branch} onto ${baseBranch}?`,
      body: t`This replays the commits of ${branch} on top of the latest ${baseBranch}. If they conflict, the rebase is aborted and nothing changes.`,
      confirmLabel: t`Rebase onto ${baseBranch}`,
      variant: "primary",
      withMessage: false,
      run: async () => {
        const created = await projectsRebasesCreate(projectId);
        onchanged(
          created.outcome === "rebased"
            ? t`Rebased ${branch} onto ${baseBranch}.`
            : t`${branch} already has every commit of ${baseBranch}.`,
        );
      },
    });
  }

  function askToMerge() {
    ask({
      title: t`Merge ${branch} into ${baseBranch}?`,
      body: t`This fast-forwards ${baseBranch} with ${branch}, then removes the worktree, deletes the branch and stops the project's agents.`,
      confirmLabel: t`Merge into ${baseBranch}`,
      variant: "danger",
      withMessage: false,
      run: async () => onfinished(await projectsMerge(projectId)),
    });
  }

  function askToClose() {
    ask({
      title: t`Turn ${branch} into a branch?`,
      body: t`This removes the worktree and stops the project's agents. The branch ${branch} is kept.`,
      confirmLabel: t`Turn into branch`,
      variant: "danger",
      withMessage: false,
      run: async () => onfinished(await projectsClose(projectId)),
    });
  }

  /** @param {{name: string, path: string}} missing */
  function askToCloseInArcOnly(missing) {
    const name = missing.name;
    ask({
      title: t`Close ${name} in Arc only?`,
      body: t`This marks the project closed in Arc and stops its agents. Nothing on disk changes. Whatever is left of its branch stays as it is.`,
      confirmLabel: t`Close in Arc only`,
      variant: "danger",
      withMessage: false,
      run: async () => onfinished(await projectsClose(projectId)),
    });
  }
</script>

<ChoiceMenu {label} title={t`${label}: ${summary}`}>
  {#snippet children({ close })}
    {#if missingWorktree}
      {@const path = missingWorktree.path}
      <li class="menu-title font-normal whitespace-normal text-base-content/70">
        <span>{t`The worktree at ${path} is gone. It may have been removed outside Arc, so git can't remove it.`}</span>
      </li>
      <MenuChoice
        label={t`Close in Arc only`}
        explanation={t`Marks the project closed in Arc and stops its agents. Nothing on disk changes. Whatever is left of its branch stays as it is.`}
        onclick={() => {
          close();
          askToCloseInArcOnly(missingWorktree);
        }}
      />
    {:else if !git}
      <li class="menu-title font-normal whitespace-normal text-base-content/70">
        <span>{t`Git couldn't read the worktree's status.`}</span>
      </li>
    {:else if git.dirty}
      <li class="menu-title font-normal whitespace-normal text-base-content/70">
        <span class="mb-1.5 font-semibold">{summary}</span>
        <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5">
          <dt class="font-semibold">{t`Branch`}</dt>
          <dd>{branch}</dd>
          {#if git.upstream}
            <dt class="font-semibold">{t`Upstream`}</dt>
            <dd>{git.upstream}</dd>
            <dt class="font-semibold">{t`Commits`}</dt>
            <dd>{t`${git.ahead} ahead, ${git.behind} behind`}</dd>
          {/if}
          {#each changeCounts as [label, count] (label)}
            <dt class="font-semibold">{label}</dt>
            <dd>{count}</dd>
          {/each}
        </dl>
        <span class="mt-1.5">{t`Commit or remove the changes before rebasing, merging or turning it into a branch.`}</span>
      </li>
      <MenuChoice
        label={t`Commit`}
        explanation={t`Commits every change in the worktree with a message you write, without asking an agent.`}
        onclick={() => {
          close();
          askToCommit();
        }}
      />
    {:else}
      <MenuChoice
        label={t`Rebase onto ${baseBranch}`}
        explanation={t`Replays the commits of ${branch} on top of the latest ${baseBranch}, so it can fast-forward it. A conflict aborts the rebase and leaves the worktree as it was.`}
        onclick={() => {
          close();
          askToRebase();
        }}
      />
      <MenuChoice
        label={t`Merge into ${baseBranch}`}
        explanation={t`Fast-forwards ${baseBranch} with ${branch}, then removes the worktree, deletes the branch and stops the project's agents. The work lives on in ${baseBranch}.`}
        onclick={() => {
          close();
          askToMerge();
        }}
      />
      <MenuChoice
        label={t`Turn into branch`}
        explanation={t`Removes the worktree and stops the project's agents but keeps the branch ${branch}, to check out, merge or delete later.`}
        onclick={() => {
          close();
          askToClose();
        }}
      />
    {/if}
  {/snippet}
</ChoiceMenu>

{#if pending}
  <ConfirmDialog
    title={pending.title}
    confirmLabel={pending.confirmLabel}
    variant={pending.variant}
    {busy}
    {error}
    onconfirm={confirmThenRun}
    oncancel={() => (pending = null)}
  >
    <Text>{pending.body}</Text>
    {#if pending.withMessage}
      <Label text={t`Commit message`}>
        <Textarea name="message" required rows="3" />
      </Label>
    {/if}
  </ConfirmDialog>
{/if}
