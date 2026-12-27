<!-- A plan's file, line by line, as core/src/app/plans_files.rs reads
     it: headings, groups, items, quotes and paragraphs, each on its own
     line, and code blocks and tables whole. An item with `- [ ]` has an
     empty box: not agreed yet. A line's → opens its file's page, and so
     does a link to a file of the plan in its words. -->
<script>
  import { navigateToUrl } from "../../../lib/router.js";
  import { Heading, Link, Text } from "../../../lib/components/index.js";
  import { planFileUrl, planLineElementId, planLinkUrl } from "./plans.js";

  /**
   * @typedef {Object} Props
   * @property {string} projectId
   * @property {string} plan the plan's folder name
   * @property {import("../../../lib/core/http-api.js").PlanLine[]} lines
   */

  /** @type {Props} */
  let { projectId, plan, lines } = $props();

  /**
   * Opens a link to a file of the plan, or to an artifact, as a page of the app.
   * @param {MouseEvent} event
   */
  function openLink(event) {
    const anchor = /** @type {HTMLElement} */ (event.target).closest("a");
    const href = anchor?.getAttribute("href");
    if (!href || event.metaKey || event.ctrlKey) return;
    const url = planLinkUrl(projectId, plan, href);
    if (url === null) return;
    event.preventDefault();
    navigateToUrl(url);
  }

  /** @param {1 | 2 | 3 | number} level */
  function headingLevel(level) {
    return level <= 2 ? 2 : 3;
  }
</script>

{#snippet arrow(/** @type {string | null} */ link)}
  {#if link}
    <Link href={planFileUrl(projectId, plan, link)} class="ml-1 font-bold text-primary no-underline" title={link}>→</Link>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="plan-lines" onclick={openLink}>
  {#each lines as line (line.number)}
    <div id={planLineElementId(line.number)} class="plan-line scroll-mt-20">
      {#if line.kind === "heading"}
        <Heading level={headingLevel(line.level)} class={line.level <= 2 ? "mt-7 mb-1 text-xl font-semibold" : "mt-5 mb-1 text-base font-semibold"}>
          <span class="plan-html">{@html line.html}</span>{@render arrow(line.link)}
        </Heading>
      {:else if line.kind === "group"}
        <Text class="mt-3 font-bold"><span class="plan-html">{@html line.html}</span>{@render arrow(line.link)}</Text>
      {:else if line.kind === "item"}
        <div class="flex items-start gap-2 py-0.5" style:padding-left="{line.indent * 1.25}rem">
          <span class="flex w-5 flex-none justify-center text-base-content/50">
            {#if line.open}
              <span class="mt-1.5 size-3.5 rounded border-[1.5px] border-base-content/50"></span>
            {:else if line.marker}
              <!-- untranslated: a list's number -->
              {line.marker}
            {:else}
              <!-- untranslated: a bullet -->
              •
            {/if}
          </span>
          <Text as="span" class="min-w-0 flex-1"><span class="plan-html">{@html line.html}</span>{@render arrow(line.link)}</Text>
        </div>
      {:else if line.kind === "quote"}
        <div class="my-1 border-l-[3px] border-base-content/15 pl-3 text-base-content/70">
          <Text><span class="plan-html">{@html line.html}</span>{@render arrow(line.link)}</Text>
        </div>
      {:else if line.kind === "code" || line.kind === "table"}
        <div class="plan-block my-2">{@html line.html}</div>
      {:else if line.kind === "rule"}
        <hr class="my-4 border-base-content/10" />
      {:else}
        <Text class="py-0.5"><span class="plan-html">{@html line.html}</span>{@render arrow(line.link)}</Text>
      {/if}
    </div>
  {/each}
</div>

<style>
  .plan-lines :global(.plan-html a),
  .plan-lines :global(.plan-block a) {
    color: var(--color-primary);
    text-decoration: underline;
  }
  .plan-lines :global(code) {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 0.875em;
  }
  .plan-lines :global(.plan-block pre) {
    overflow-x: auto;
    border-radius: 0.5rem;
    background: color-mix(in oklab, currentColor 6%, transparent);
    padding: 0.75rem 1rem;
  }
  .plan-lines :global(.plan-block table) {
    border-collapse: collapse;
  }
  .plan-lines :global(.plan-block :is(th, td)) {
    border: 1px solid color-mix(in oklab, currentColor 20%, transparent);
    padding: 0.25rem 0.5rem;
  }
</style>
