<!-- One of a few choices, like a tab bar, small for a toolbar or a
     header. From Code Reviewer. -->
<script>
  /**
   * @typedef {Object} Props
   * @property {string} value
   * @property {{ value: string, label: string }[]} options
   * @property {(value: string) => void} onchange
   * @property {string} [title]
   * @property {any} [class]
   */

  /** @type {Props} */
  let { value, options, onchange, title, class: class_ } = $props();
</script>

<div class={["inline-flex overflow-hidden rounded-lg border border-base-300 text-[11px]", class_]} role="group" {title}>
  {#each options as option (option.value)}
    <button
      type="button"
      onclick={() => onchange(option.value)}
      aria-pressed={option.value === value}
      class={[
        "cursor-pointer px-2.5 py-0.5",
        option.value === value ? "bg-base-content font-semibold text-base-100" : "bg-base-100 text-base-content/60 hover:text-base-content",
      ]}
    >
      {option.label}
    </button>
  {/each}
</div>
