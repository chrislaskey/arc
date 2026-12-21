<!-- One of an agent's messages (Message in core/src/services/agents/messages.rs):
     the person's prompt or the agent's answer, with its thinking and its
     tool calls folded, each call's result inside it, or a note the
     agent's CLI wrote, folded to one line. From Code Reviewer's
     ChatMessage. -->
<script>
  import { t } from "ttag";
  import { Text } from "../../../lib/components/index.js";

  /** @type {{ message: import("../../../lib/core/http-api.js").Message, hasToolResults?: boolean }} */
  let { message, hasToolResults = true } = $props();

  let time = $derived(message.timestamp ? new Date(message.timestamp).toLocaleTimeString() : "");

  /** @param {string} role */
  function roleLabel(role) {
    switch (role) {
      case "user":
        return t`You`;
      case "assistant":
        return t`Agent`;
      default:
        return t`Agent CLI`;
    }
  }

  /** @param {string} kind */
  function noteLabel(kind) {
    switch (kind) {
      case "context":
        return t`Context`;
      case "compact_summary":
        return t`Conversation summary`;
      case "command":
        return t`Command`;
      case "command_output":
        return t`Command output`;
      case "task_notification":
        return t`Background task`;
      case "interrupted":
        return t`Interrupted`;
      default:
        return t`Note`;
    }
  }
</script>

{#snippet toolText(/** @type {import("../../../lib/core/http-api.js").ToolText} */ text, isError = false)}
  <pre class={["tool-text", isError && "text-error"]}>{text.text}</pre>
  {#if text.truncated}
    <Text tone="muted" size="sm">{t`Cut short, the rest is in the transcript.`}</Text>
  {/if}
{/snippet}

{#snippet header()}
  <span class="font-semibold">{roleLabel(message.role)}</span>
  <time class="text-base-content/60" datetime={message.timestamp ?? undefined}>{time}</time>
{/snippet}

{#snippet parts()}
  {#each message.parts as part, index (index)}
    {#if part.type === "text"}
      <!-- The server renders the Markdown with raw HTML left out. -->
      <div class="message-text">{@html part.html}</div>
    {:else if part.type === "plain_text"}
      {@render toolText(part.text)}
    {:else if part.type === "thinking"}
      <details class="fold">
        <summary>{t`Thinking`}</summary>
        <Text tone="muted" class="mt-1 whitespace-pre-wrap italic">{part.text}</Text>
      </details>
    {:else if part.type === "tool_use"}
      <details class="fold">
        <summary>
          <span class="flex-none font-semibold">{part.name}</span>
          <span class="fold-summary">{part.summary}</span>
          {#if !part.result && hasToolResults}
            <span class="flex-none text-base-content/60">· {t`no result yet`}</span>
          {:else if part.result?.is_error}
            <span class="flex-none text-error">· {t`failed`}</span>
          {/if}
        </summary>
        <Text class="fold-label">{t`Input`}</Text>
        {@render toolText(part.input)}
        {#if part.result}
          <Text class="fold-label">{t`Result`}</Text>
          {@render toolText(part.result.output, part.result.is_error)}
        {/if}
      </details>
    {:else if part.type === "tool_result"}
      <details class="fold">
        <summary>{t`Tool result`}</summary>
        {@render toolText(part.result.output, part.result.is_error)}
      </details>
    {/if}
  {/each}
{/snippet}

{#if message.note}
  <details class="fold note">
    <summary>
      {@render header()}
      <span class="flex-none font-semibold">{noteLabel(message.note.kind)}</span>
      <span class="fold-summary">{message.note.summary}</span>
    </summary>
    {@render parts()}
  </details>
{:else}
  <article class={["message", message.role === "user" ? "message-user" : "message-assistant"]}>
    <header class="flex items-baseline gap-2 text-xs">{@render header()}</header>
    {@render parts()}
  </article>
{/if}

<style>
  .message {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.85rem 1.1rem;
    border-radius: var(--radius-box);
    background: var(--color-base-100);
  }

  .message-user {
    box-shadow: 0 1px 3px color-mix(in oklab, var(--color-base-content) 15%, transparent);
  }

  .message-assistant {
    border: 1px solid color-mix(in oklab, var(--color-base-content) 10%, transparent);
  }

  .note {
    padding: 0.4rem 1.1rem;
    border-radius: var(--radius-box);
    background: var(--color-base-100);
    border: 1px dashed color-mix(in oklab, var(--color-base-content) 18%, transparent);
  }

  .fold {
    font-size: 0.85rem;
  }

  .fold > summary {
    cursor: pointer;
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    min-width: 0;
    list-style: none;
    color: color-mix(in oklab, var(--color-base-content) 70%, transparent);
  }

  .fold > summary::-webkit-details-marker {
    display: none;
  }

  /* The flex summary loses its marker, so it draws one. */
  .fold > summary::before {
    content: "▸";
    flex: none;
    width: 0.7rem;
  }

  .fold[open] > summary::before {
    content: "▾";
  }

  .fold-summary {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  :global(.fold-label) {
    margin-top: 0.5rem;
    font-weight: 600;
    font-size: 0.75rem;
  }

  .tool-text {
    margin-top: 0.25rem;
    padding: 0.5rem 0.75rem;
    max-height: 24rem;
    overflow: auto;
    border-radius: 6px;
    background: color-mix(in oklab, var(--color-base-content) 5%, transparent);
    font-size: 0.78rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* The Markdown the server rendered: readable paragraphs and lists,
     with code and tables at full width. */
  .message-text {
    line-height: 1.7;
    overflow-wrap: anywhere;
  }

  .message-text :global(> * + *) {
    margin-top: 0.75rem;
  }

  .message-text :global(:is(p, ul, ol)) {
    max-width: 42rem;
  }

  .message-text :global(ul) {
    list-style: disc;
    padding-left: 1.5rem;
  }

  .message-text :global(ol) {
    list-style: decimal;
    padding-left: 1.5rem;
  }

  .message-text :global(:is(h1, h2, h3, h4)) {
    font-weight: 600;
  }

  .message-text :global(code) {
    padding: 0.1rem 0.3rem;
    border-radius: 4px;
    background: color-mix(in oklab, var(--color-base-content) 7%, transparent);
    font-size: 0.85em;
  }

  .message-text :global(pre) {
    padding: 0.6rem 0.8rem;
    overflow: auto;
    border-radius: 6px;
    background: color-mix(in oklab, var(--color-base-content) 5%, transparent);
  }

  .message-text :global(pre code) {
    padding: 0;
    background: none;
  }

  .message-text :global(a) {
    text-decoration: underline;
  }

  .message-text :global(table) {
    border-collapse: collapse;
  }

  .message-text :global(:is(th, td)) {
    padding: 0.25rem 0.5rem;
    border: 1px solid color-mix(in oklab, var(--color-base-content) 15%, transparent);
  }

  /* Text the agent's CLI took in as a paste: a faint rule and softer
     text, since it reads on from the prompt. */
  .message-text :global(.message-pasted) {
    padding-left: 0.75rem;
    border-left: 2px solid color-mix(in oklab, var(--color-base-content) 15%, transparent);
    color: color-mix(in oklab, var(--color-base-content) 80%, transparent);
  }
</style>
