<!-- A git status line like a zsh prompt, from Code Reviewer: the
     repository, the branch (yellow with changes, green when clean), then
     ✔ staged, ✘ unstaged, ✂ untracked and ⚠ conflicted, each with its
     count when more than one, then commits ahead of or behind the
     upstream. -->
<script>
  import { msgid, ngettext, t } from "ttag";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").GitStatus} git
   */

  /** @type {Props} */
  let { git } = $props();

  let branch = $derived(git.branch ?? git.commit ?? t`no commits`);
  let branchTitle = $derived.by(() => {
    const { branch, upstream, commit } = git;
    if (branch) return upstream ? t`Branch ${branch}, tracking ${upstream}` : t`Branch ${branch}`;
    return commit ? t`Detached HEAD at ${commit}` : t`Detached HEAD`;
  });
  let changes = $derived(
    /** @type {[number, string, string, string][]} */ ([
      [git.staged, "text-success", "✔", ngettext(msgid`${git.staged} staged`, `${git.staged} staged`, git.staged)],
      [git.unstaged, "text-error", "✘", ngettext(msgid`${git.unstaged} unstaged`, `${git.unstaged} unstaged`, git.unstaged)],
      [git.untracked, "text-[oklch(0.6_0.22_330)]", "✂", ngettext(msgid`${git.untracked} untracked`, `${git.untracked} untracked`, git.untracked)],
      [git.conflicted, "text-error", "⚠", ngettext(msgid`${git.conflicted} conflicted`, `${git.conflicted} conflicted`, git.conflicted)],
    ]).filter(([count]) => count > 0),
  );
</script>

<div class="flex min-w-0 gap-2 overflow-hidden font-mono text-xs whitespace-nowrap">
  {#if git.repository_name}<span class="text-base-content/60">{git.repository_name}</span>{/if}
  <span class={["truncate", git.dirty ? "text-warning" : "text-success"]} title={branchTitle}>{branch}</span>
  {#each changes as [count, className, symbol, title] (symbol)}
    <span class={className} {title}>{count > 1 ? `${symbol} ${count}` : symbol}</span>
  {/each}
  {#if git.ahead > 0 || git.behind > 0}
    <span class="text-base-content/60" title={t`${git.ahead} ahead of, ${git.behind} behind ${git.upstream}`}>
      {git.ahead > 0 ? `↑${git.ahead}` : ""}{git.behind > 0 ? `↓${git.behind}` : ""}
    </span>
  {/if}
</div>
