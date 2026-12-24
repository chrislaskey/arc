<!-- An info icon that opens a raised box of more about what is beside it,
     closing on a click outside it and on Escape. A details element, since
     WebKit doesn't focus a clicked button. From Code Reviewer. -->
<script>
  import { Icon } from "../../components/index.js";

  /**
   * @typedef {Object} Props
   * @property {string} title
   * @property {string} [icon]
   * @property {any} [class] more classes, like daisyUI's `dropdown-end` to open to the left
   * @property {import("svelte").Snippet} children
   */

  /** @type {Props} */
  let { title, icon = "hero-information-circle", class: class_ = "", children } = $props();

  let open = $state(false);
  /** @type {HTMLDetailsElement | undefined} */
  let element = $state();

  /** @param {MouseEvent} event */
  function closeWhenClickedOutside(event) {
    if (open && element && event.target instanceof Node && !element.contains(event.target)) open = false;
  }

  /** @param {KeyboardEvent} event */
  function closeOnEscape(event) {
    if (event.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={closeWhenClickedOutside} onkeydown={closeOnEscape} />

<details class={["dropdown", class_]} bind:open bind:this={element}>
  <summary class="flex cursor-pointer list-none text-base-content/50 hover:text-base-content" {title} aria-label={title}>
    <Icon name={icon} class="size-[1.1rem]" />
  </summary>
  <div
    class="dropdown-content z-20 mt-1 w-[30rem] max-w-[calc(100vw-3rem)] rounded-[10px] bg-base-100 p-4 text-sm leading-relaxed text-base-content/70 shadow-(--raised-shadow)"
  >
    {@render children()}
  </div>
</details>

<style>
  summary::-webkit-details-marker {
    display: none;
  }
</style>
