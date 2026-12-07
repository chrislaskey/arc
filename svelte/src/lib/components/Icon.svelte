<!-- A heroicon by its `hero-*` class, see ../../../vendor/heroicons.js,
     or a logo by its `logo-*` name, see logos.js. -->
<script>
  import { LOGOS } from "./logos.js";

  /**
   * @typedef {Object} Props
   * @property {any} [class]
   * @property {string} name
   */

  /** @type {Props} */
  let { class: class_ = "size-4", name } = $props();

  let logo = $derived(LOGOS[name]);
</script>

{#if logo}
  <svg class={class_} viewBox={logo.viewBox} aria-hidden="true">
    {#each logo.paths as path (path.d)}
      <path d={path.d} fill={path.fill ?? "currentColor"} />
    {/each}
  </svg>
{:else}
  <span class={[name, class_]}></span>
{/if}
