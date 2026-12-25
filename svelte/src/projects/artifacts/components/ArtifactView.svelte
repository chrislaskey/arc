<!-- One artifact, shown by its kind: an image, a page or a PDF in a
     sandboxed frame from its link, Markdown as the HTML core made of it
     (raw HTML left out), text with syntax colours, or a player. Other
     kinds, and text too large to show, say so; the page's Open in
     browser opens them. `reloads` counts the page's Reloads, which load
     the frame again. -->
<script>
  import { t } from "ttag";
  import { Text } from "../../../lib/components/index.js";
  import { highlightTextLines, languageForPath } from "../../../lib/arc/syntax_highlight.js";
  import { ARTIFACT_FRAME_SANDBOX, artifactName } from "./artifacts.js";

  /**
   * @typedef {Object} Props
   * @property {import("../../../lib/core/http-api.js").Artifact} artifact
   * @property {string | null} url the file's address, null without a link
   * @property {number} reloads
   */

  /** @type {Props} */
  let { artifact, url, reloads } = $props();

  let file = $derived(artifact.file);
  let content = $derived(artifact.content);
  let textLines = $derived(content.type === "text" ? content.text.split("\n") : []);
  let tokens = $derived(content.type === "text" ? highlightTextLines(content.text, languageForPath(file.path)) : null);
</script>

{#if content.type === "markdown"}
  <article class="artifact-markdown rounded-box border border-base-content/10 bg-base-100 p-6">
    {@html content.html}
  </article>
{:else if content.type === "text"}
  <pre class="code-syntax overflow-auto rounded-box border border-base-content/10 bg-base-100 py-3 text-sm leading-6"><code
      >{#each textLines as line, index (index)}<span class="flex"><span
            class="w-12 flex-none pr-3 text-right text-base-content/40 select-none">{index + 1}</span
          ><span class="pr-4 whitespace-pre"
            >{#if tokens?.[index]}{#each tokens[index] as token, tokenIndex (tokenIndex)}<span class={token.className}
                  >{token.text}</span
                >{/each}{:else}{line}{/if}</span
          ></span
        >{/each}</code
    ></pre>
{:else if content.type === "too_large"}
  <Text tone="muted">{t`This file is too large to show here. Open it in the browser.`}</Text>
{:else if content.type === "not_text"}
  <Text tone="muted">{t`This file isn't text Arc can show. Open it in the browser.`}</Text>
{:else if !url}
  <Text tone="muted">{t`The file's link could not be made, so it can't be shown.`}</Text>
{:else if file.kind === "image"}
  <div class="flex justify-center rounded-box border border-base-content/10 bg-base-200 p-4">
    <img src={url} alt={artifactName(file.path)} class="max-h-[75vh] max-w-full object-contain" />
  </div>
{:else if file.kind === "html" || file.kind === "pdf"}
  {#key reloads}
    <iframe
      src={url}
      title={artifactName(file.path)}
      sandbox={file.kind === "html" ? ARTIFACT_FRAME_SANDBOX : undefined}
      class="h-[calc(100dvh-14rem)] min-h-96 w-full rounded-box border border-base-content/10 bg-white"
    ></iframe>
  {/key}
{:else if file.kind === "video"}
  <!-- An agent's recording has no captions. -->
  <!-- svelte-ignore a11y_media_has_caption -->
  <video src={url} controls class="max-h-[75vh] w-full rounded-box bg-black"></video>
{:else if file.kind === "audio"}
  <audio src={url} controls class="w-full"></audio>
{:else}
  <Text tone="muted">{t`Arc can't show this kind of file. Open it in the browser.`}</Text>
{/if}

<style>
  .artifact-markdown :global(> * + *) {
    margin-top: 0.75rem;
  }
  .artifact-markdown :global(h1) {
    font-size: 1.5rem;
    font-weight: 600;
  }
  .artifact-markdown :global(h2) {
    font-size: 1.25rem;
    font-weight: 600;
    margin-top: 1.5rem;
  }
  .artifact-markdown :global(h3) {
    font-weight: 600;
    margin-top: 1.25rem;
  }
  .artifact-markdown :global(ul) {
    list-style: disc;
    padding-left: 1.5rem;
  }
  .artifact-markdown :global(ol) {
    list-style: decimal;
    padding-left: 1.5rem;
  }
  .artifact-markdown :global(a) {
    text-decoration: underline;
  }
  .artifact-markdown :global(code) {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 0.875em;
  }
  .artifact-markdown :global(pre) {
    overflow-x: auto;
    border-radius: 0.5rem;
    background: color-mix(in oklab, currentColor 6%, transparent);
    padding: 0.75rem 1rem;
  }
  .artifact-markdown :global(blockquote) {
    border-left: 3px solid color-mix(in oklab, currentColor 25%, transparent);
    padding-left: 1rem;
    opacity: 0.85;
  }
  .artifact-markdown :global(table) {
    border-collapse: collapse;
  }
  .artifact-markdown :global(:is(th, td)) {
    border: 1px solid color-mix(in oklab, currentColor 20%, transparent);
    padding: 0.25rem 0.5rem;
  }
</style>
