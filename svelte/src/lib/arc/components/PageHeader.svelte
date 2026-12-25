<!-- The top of a page: its title, then an optional description with the
     optional actions on its right, top aligned. Given `backHref`, the
     title is a link up a level, with a < before it, that looks like the
     plain title. From Code Reviewer. -->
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

<header class="pb-6">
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
  {#if description || actions}
    <div class="mt-1 flex items-start justify-between gap-6">
      {#if description}
        <Text class="text-base-content/70">{@render description()}</Text>
      {/if}
      {#if actions}
        <div class="ml-auto flex flex-none gap-2">{@render actions()}</div>
      {/if}
    </div>
  {/if}
</header>
