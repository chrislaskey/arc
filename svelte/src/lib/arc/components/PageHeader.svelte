<!-- The top of a page: its title, then an optional description with the
     optional actions on its right, top aligned. From Code Reviewer. -->
<script>
  import { Heading, Text } from "../../components/index.js";

  /**
   * @typedef {Object} Props
   * @property {import("svelte").Snippet} children the title
   * @property {import("svelte").Snippet} [description]
   * @property {import("svelte").Snippet} [actions]
   */

  /** @type {Props} */
  let { children, description, actions } = $props();
</script>

<header class="pb-6">
  <Heading level={1} class="text-2xl leading-9 font-semibold">
    {@render children()}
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
