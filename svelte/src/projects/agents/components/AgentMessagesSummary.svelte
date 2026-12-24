<!-- What an agent's transcript holds, counted over all its messages
     whatever the page shows (MessagesSummary in
     core/src/services/agents/messages.rs), and where it was read from.
     From Code Reviewer's ChatSummary. -->
<script>
  import { jt, msgid, ngettext, t } from "ttag";
  import { TranslatedParts } from "../../../lib/components/index.js";
  import { dateTimeFormat } from "../../../lib/formats.js";
  import { AGENT_PROGRAM_NAMES, contextUsageText, timeAgo } from "./messages_formats.js";

  /** @type {{ transcript: import("../../../lib/core/http-api.js").Transcript }} */
  let { transcript } = $props();

  let summary = $derived(transcript.summary);
  let agentName = $derived(AGENT_PROGRAM_NAMES[transcript.agent] ?? t`The agent`);
  let messageCount = $derived(transcript.messages.length);
  let counts = $derived([
    [t`Your prompts`, summary.prompts],
    [t`Agent messages`, summary.assistant_messages],
    [t`${agentName} notes`, summary.notes],
    [t`Thinking`, summary.thinking_blocks],
    [t`Tool calls`, summary.tool_calls],
  ]);

  /** @param {string | null} timestamp */
  function timeOf(timestamp) {
    if (!timestamp) return t`unknown`;
    return `${dateTimeFormat(timestamp)} (${timeAgo(Date.parse(timestamp))})`;
  }
</script>

{#snippet transcriptPath()}<code class="break-all">{transcript.path}</code>{/snippet}

<p class="mb-1.5 font-semibold text-base-content">{ngettext(msgid`${messageCount} message`, `${messageCount} messages`, messageCount)}</p>
<dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5">
  {#each counts as [label, count] (label)}
    <dt class="font-semibold">{label}</dt>
    <dd>{count}</dd>
  {/each}
  {#if transcript.has_tool_results}
    <dt class={["font-semibold", summary.failed_tool_calls > 0 && "text-error"]}>{t`Failed tool calls`}</dt>
    <dd>{summary.failed_tool_calls}</dd>
    <dt class="font-semibold">{t`Without a result yet`}</dt>
    <dd>{summary.tool_calls_without_result}</dd>
  {/if}
  {#if transcript.context_usage}
    <dt class="font-semibold">{t`Context window`}</dt>
    <dd>{contextUsageText(transcript.context_usage)}</dd>
  {/if}
  <dt class="font-semibold">{t`Started`}</dt>
  <dd>{timeOf(summary.started_at)}</dd>
  <dt class="font-semibold">{t`Last message`}</dt>
  <dd>{timeOf(summary.last_message_at)}</dd>
</dl>
{#if summary.tool_calls_by_name.length > 0}
  <p class="mt-3 mb-1.5 font-semibold text-base-content">{t`Tool calls by tool`}</p>
  <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5">
    {#each summary.tool_calls_by_name as { name, count } (name)}
      <!-- untranslated: a tool's name -->
      <dt class="font-semibold">{name}</dt>
      <dd>{count}</dd>
    {/each}
  </dl>
{/if}
<p class="mt-2">
  {t`${agentName} notes are lines it writes as yours, like context it adds and commands you run. All shows them folded.`}
</p>
{#if !transcript.has_tool_results}
  <p class="mt-2">{t`${agentName}'s transcript leaves out tool results, and only your prompts have a time.`}</p>
{/if}
<p class="mt-2">
  <TranslatedParts
    parts={jt`Read from ${transcriptPath}, the transcript ${agentName} writes as it works. It isn't documented, so lines it can't read are left out, and long tool inputs and results are cut short.`}
  />
</p>
