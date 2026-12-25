<!-- A button with a caret that drops down a menu of choices (MenuChoice),
     each a title with a sentence saying what it does. From Code Reviewer.
     The menu closes on a click outside it and on Escape; `children` gets
     `close` to call after a choice. A details element rather than
     daisyUI's focus-based dropdown, since WebKit doesn't focus a clicked
     button. On small windows the menu spans the window, just below the
     button, since it is wider than a phone. Given `ondoubleclick`, a
     double click on the button closes the menu the first click opened
     and calls it instead; `onopen` is called each time the menu opens. -->
<script>
  import { Icon } from "../../components/index.js";

  /**
   * @typedef {Object} Props
   * @property {string} [label]
   * @property {string} [icon] an icon before the label, or alone without one
   * @property {boolean} [caret] the down arrow after the label, on by default
   * @property {string} [title]
   * @property {any} [class]
   * @property {"start" | "end"} [align] which edge of the button the menu lines up with
   * @property {import("svelte").Snippet<[{ close: () => void }]>} children
   * @property {() => void} [ondoubleclick]
   * @property {() => void} [onopen]
   */

  /** @type {Props} */
  let { label, icon, caret = true, title, class: class_ = "btn max-sm:btn-sm", align = "end", children, ondoubleclick, onopen } = $props();

  let open = $state(false);
  /** @type {HTMLDetailsElement | undefined} */
  let element = $state();
  /** @type {HTMLElement | undefined} */
  let button = $state();
  let menuTop = $state(0);

  $effect(() => {
    if (open) placeMenuBelowButton();
  });

  function placeMenuBelowButton() {
    if (open && button) menuTop = button.getBoundingClientRect().bottom;
  }

  function close() {
    open = false;
  }

  /** @param {MouseEvent} event */
  function doubleClickInsteadOfToggle(event) {
    if (!ondoubleclick || event.detail !== 2) return;
    event.preventDefault();
    open = false;
    ondoubleclick();
  }

  /** @param {MouseEvent} event */
  function closeWhenClickedOutside(event) {
    if (open && element && event.target instanceof Node && !element.contains(event.target)) open = false;
  }

  /** @param {KeyboardEvent} event */
  function closeOnEscape(event) {
    if (event.key === "Escape") open = false;
  }
</script>

<svelte:window
  onclick={closeWhenClickedOutside}
  onkeydown={closeOnEscape}
  onscrollcapture={placeMenuBelowButton}
  onresize={placeMenuBelowButton}
/>

<details class={["dropdown", align === "start" ? "dropdown-start" : "dropdown-end"]} bind:open bind:this={element} ontoggle={(event) => event.currentTarget.open && onopen?.()}>
  <summary class={class_} {title} aria-label={label ? undefined : title} bind:this={button} onclick={doubleClickInsteadOfToggle}>
    {#if icon}<Icon name={icon} class="size-4" />{/if}
    {label ?? ""}
    {#if caret}<Icon name="hero-chevron-down-micro" class="size-4" />{/if}
  </summary>
  <ul
    class="dropdown-content menu z-20 mt-1 w-[24rem] rounded-xl border border-base-300 bg-base-100 p-2 shadow-lg max-sm:fixed! max-sm:inset-x-4 max-sm:top-(--menu-top) max-sm:w-auto"
    style:--menu-top="{menuTop}px"
  >
    {@render children({ close })}
  </ul>
</details>
