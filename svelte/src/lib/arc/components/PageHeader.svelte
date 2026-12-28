<!-- The top of a page: on the left its title, with an optional
     description under it; on the right the optional actions, aligned
     with the title. Given `backHref`, the title is a link up a level,
     with a < before it, that looks like the plain title. From Code
     Reviewer. -->
<script>
  import { Heading, Icon, Text } from "../../components/index.js";

  /**
   * @typedef {Object} Props
   * @property {import("svelte").Snippet} children the title
   * @property {import("svelte").Snippet} [description]
   * @property {import("svelte").Snippet} [actions]
   * @property {string} [backHref] the page a level up
   */

  /** @type {Props} */
  let { children, description, actions, backHref } = $props();
</script>

<header class="flex items-start justify-between gap-6 pb-6">
  <div class="min-w-0">
    <Heading level={1} class="text-2xl leading-9 font-semibold">
      {#if backHref}
        <a href={backHref} class="-ml-1 inline-flex items-center gap-1 text-inherit no-underline">
          <Icon name="hero-chevron-left" class="size-5 flex-none" />
          {@render children()}
        </a>
      {:else}
        {@render children()}
      {/if}
    </Heading>
    {#if description}
      <Text class="mt-1 text-base-content/70">{@render description()}</Text>
    {/if}
  </div>
  {#if actions}
    <div class="flex flex-none items-center gap-2 pt-0.5">{@render actions()}</div>
  {/if}
</header>
