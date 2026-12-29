<!-- The lines of a diff with two line number gutters, signs and syntax colours.
     With `onaddcomment`, each line of the new side shows a + at its left
     on hover, and its new line number selects it (shift-click: a range,
     shown as `selected`). `belowLine` draws what goes under a line of the
     new side, such as its comments, as wide as the box, not the code.
     `fontSize` and `lineHeight`, in pixels, size the code's text. -->
<script>
  import { t } from "ttag";
  import { Icon } from "../../components/index.js";
  import { highlightDiffLines } from "../syntax_highlight.js";

  /**
   * @type {{
   *   lines: any[],
   *   language: string | null,
   *   selected?: { start: number, end: number } | null,
   *   onaddcomment?: (lineNumber: number) => void,
   *   onselectline?: (lineNumber: number, extend: boolean) => void,
   *   belowLine?: import("svelte").Snippet<[number]>,
   *   fontSize?: number,
   *   lineHeight?: number,
   * }}
   */
  let { lines, language, selected = null, onaddcomment, onselectline, belowLine, fontSize = 11, lineHeight = 20 } = $props();

  const LINE_STYLES = {
    context: { row: "", sign: " ", signText: "" },
    added: { row: "bg-success/15", sign: "+", signText: "text-success" },
    removed: { row: "bg-error/15", sign: "−", signText: "text-error" },
  };

  let tokens = $derived(highlightDiffLines(lines, language));
  let visibleWidth = $state(0);

  /** True when lines were left out between the two, judged by their line numbers. */
  function hasGapBetween(previous, line) {
    if (!previous) return false;
    const jumped = (before, after) => before !== null && after !== null && after > before + 1;
    return jumped(previous.old_number, line.old_number) || jumped(previous.new_number, line.new_number);
  }

  /** @param {number | null} number */
  function isSelected(number) {
    return number !== null && selected !== null && number >= selected.start && number <= selected.end;
  }
</script>

<div
  class="overflow-x-auto pb-2 font-mono"
  style:font-size="{fontSize}px"
  style:line-height="{lineHeight}px"
  bind:clientWidth={visibleWidth}
>
  <div class="w-max min-w-full">
    {#each lines as line, index (index)}
      {@const style = LINE_STYLES[line.kind]}
      {@const number = line.new_number}
      {#if hasGapBetween(lines[index - 1], line)}
        <div class="select-none bg-base-content/5 pl-[7.3em] text-base-content/35">⋯</div>
      {/if}
      <div class={["group relative flex", isSelected(number) ? "bg-primary/10" : style.row]}>
        {#if onaddcomment && number !== null}
          <button
            type="button"
            onclick={() => onaddcomment(number)}
            title={t`Comment on this line`}
            aria-label={t`Comment on line ${number}`}
            class={[
              "absolute top-1/2 left-1 z-[1] flex size-[18px] -translate-y-1/2 cursor-pointer items-center justify-center rounded-[5px] bg-primary text-primary-content hover:scale-110 focus-visible:opacity-100",
              selected?.end === number ? "opacity-100" : "opacity-0 group-hover:opacity-100",
            ]}
          >
            <Icon name="hero-plus-micro" class="size-3.5" />
          </button>
        {/if}
        <span class="w-[3.3em] shrink-0 select-none pr-2 text-right text-base-content/35">{line.old_number ?? ""}</span>
        {#if onselectline && number !== null}
          <button
            type="button"
            onclick={(event) => onselectline(number, event.shiftKey)}
            title={t`Select this line. Shift-click selects a range.`}
            class="w-[3.3em] shrink-0 cursor-pointer select-none pr-2 text-right text-base-content/35 hover:text-base-content"
            >{number}</button
          >
        {:else}
          <span class="w-[3.3em] shrink-0 select-none pr-2 text-right text-base-content/35">{number ?? ""}</span>
        {/if}
        <span class={["w-[1.5em] shrink-0 select-none text-center font-bold", style.signText]}>{style.sign}</span>
        <span class="code-syntax whitespace-pre pr-4">
          {#if tokens[index]}
            {#each tokens[index] as token, tokenIndex (tokenIndex)}
              {#if token.className}<span class={token.className}>{token.text}</span>{:else}{token.text}{/if}
            {/each}
          {:else}
            {line.text}
          {/if}
        </span>
      </div>
      {#if belowLine && number !== null}
        <div class="sticky left-0" style:width={visibleWidth ? `${visibleWidth}px` : undefined}>
          {@render belowLine(number)}
        </div>
      {/if}
    {/each}
  </div>
</div>
