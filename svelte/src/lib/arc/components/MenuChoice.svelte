<!-- One choice in a ChoiceMenu: its label and a sentence saying what it
     does. From Code Reviewer. -->
<script>
  /**
   * @typedef {Object} Props
   * @property {string} label
   * @property {string} explanation
   * @property {boolean} [disabled]
   * @property {(event: MouseEvent) => void} [onclick]
   */

  /** @type {Props} */
  let { label, explanation, disabled = false, onclick } = $props();
</script>

<li class:menu-disabled={disabled}>
  <button type="button" class="flex flex-col items-start gap-0.5" {disabled} {onclick}>
    <span class="font-semibold">{label}</span>
    <span class="text-sm leading-snug whitespace-normal text-base-content/60">{explanation}</span>
  </button>
</li>
