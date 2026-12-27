<!-- What isn't settled in a plan, a rounded section in the right column
     of plan.md's page: each open line (`- [ ]`), as text, under its
     section's heading. A click scrolls to the line. -->
<script>
  import { c, t } from "ttag";
  import { Text } from "../../../lib/components/index.js";
  import { planLineElementId } from "./plans.js";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").PlanOpenSection[]} sections
   */

  /** @type {Props} */
  let { sections } = $props();

  let count = $derived(sections.reduce((total, section) => total + section.lines.length, 0));

  /** @param {number} number */
  function scrollToLine(number) {
    document.getElementById(planLineElementId(number))?.scrollIntoView({ behavior: "smooth", block: "center" });
  }
</script>

<aside class="flex min-h-0 shrink flex-col overflow-hidden rounded-xl border border-base-300 bg-base-100 shadow-sm">
  <div class="flex h-11 shrink-0 items-center gap-2 border-b border-base-content/10 px-4">
    <span class="text-sm font-semibold">{c("not settled").t`Open`}</span>
    <span class="font-mono text-[11px] text-base-content/50">{count}</span>
  </div>
  <div class="overflow-y-auto p-1.5">
    {#if count === 0}
      <Text tone="muted" size="sm" class="px-2.5 py-1.5">{t`Nothing open: every line is settled.`}</Text>
    {/if}
    {#each sections as section, index (index)}
      {#if section.html}
        <div class="px-2.5 pt-2 pb-0.5 text-[11px] font-bold tracking-wide text-base-content/50 uppercase">{@html section.html}</div>
      {/if}
      {#each section.lines as line (line.number)}
        <button
          type="button"
          onclick={() => scrollToLine(line.number)}
          class="plan-open-line block w-full cursor-pointer rounded-md px-2.5 py-1 text-left text-[13px] leading-snug hover:bg-base-content/5"
        >
          {@html line.html}
        </button>
      {/each}
    {/each}
  </div>
</aside>

<style>
  /* A row is one button; a link in its words doesn't take the click. */
  .plan-open-line :global(a) {
    pointer-events: none;
  }
</style>
