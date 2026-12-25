<!-- An agent's page, at /projects/:id/agents/:agent_id: its status bar,
     then its messages, read from its transcript on the server's machine
     (core/src/app/agents_messages.rs), asked again every 2 seconds while
     the page is visible, and below them the prompt form, which types the
     prompt into the agent's terminal (core/src/app/agents_prompts.rs);
     files pasted, dropped or attached in it are saved in the project's
     artifacts directory
     (core/src/app/agents_prompt_files.rs). Stop, in the status bar,
     opens the project's agents once the agent is stopped. The controls in
     the prompt form's bottom row set how the messages show, kept on this
     device (components/messages_view.js): the prompt box above or below
     them, pinned in view or not, tall or not, the newest message first or
     last, which messages, and the size of their text. Above the prompt
     box, the Chat heading with how many messages there are, an info icon
     with what the transcript holds (AgentMessagesSummary), and Refresh.
     A review's agent has Open the review beside its name. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { agentsMessagesList, agentsPromptFilesCreate, agentsPromptsCreate, reviewsList } from "../../lib/core/index.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { navigateToUrl, pathParams } from "../../lib/router.js";
  import { projectsAgentsIndexUrl, projectsCodeReviewsShowUrl } from "../../lib/routes.js";
  import { currentAgentLoad } from "../../lib/arc/current_agent.svelte.js";
  import { AGENTS_REFRESH_MS } from "../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { Button, ErrorMessage, Heading, Icon, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import AgentMessage from "./components/AgentMessage.svelte";
  import AgentMessagesControls from "./components/AgentMessagesControls.svelte";
  import AgentMessagesSummary from "./components/AgentMessagesSummary.svelte";
  import InfoPopover from "../../lib/arc/components/InfoPopover.svelte";
  import { messagesFilter } from "./components/message_filters.js";
  import { messagesFontSizes, messagesViewGet, messagesViewUpdate } from "./components/messages_view.js";
  import AgentStatusBar from "./components/AgentStatusBar.svelte";
  import PromptForm from "./components/PromptForm.svelte";
  import { readFileAsBase64 } from "./components/prompt_files.js";

  const agentId = pathParams().agent_id;
  const agent = loaded(() => currentAgentLoad(agentId), { table: "app_agents" });
  const messages = loaded(() => agentsMessagesList(agentId), { table: "app_agents" });
  const reviews = loaded(() => reviewsList(pathParams().id), { table: "app_reviews" });
  /** The review this agent answers, when it is a review's. */
  let review = $derived(reviews.value?.find((listed) => listed.review.agent_id === agentId)?.review ?? null);

  $effect(() => repeatWhileVisible(messages.reload, AGENTS_REFRESH_MS));

  let transcript = $derived(messages.value?.transcript ?? null);
  let liveStatus = $derived(messages.value?.status.status);
  let promptDisabledReason = $derived(
    liveStatus === "stopped" ? t`The agent's terminal is gone. Continue starts a new one.` : liveStatus === "no_agent" ? t`The agent isn't running in its terminal.` : "",
  );
  let sendError = $state("");

  const view = $state(messagesViewGet());
  $effect(() => messagesViewUpdate($state.snapshot(view)));
  let fontScale = $derived(messagesFontSizes().find((size) => size.value === view.fontSize)?.scale ?? 1);
  let filteredMessages = $derived(transcript ? messagesFilter(transcript.messages, view.filter) : []);
  let totalCount = $derived(transcript?.messages.length ?? 0);
  let shownCount = $derived(filteredMessages.length);

  let refreshing = $state(false);

  async function refresh() {
    refreshing = true;
    await Promise.all([agent.reload(), messages.reload()]);
    refreshing = false;
  }
  let shownMessages = $derived(view.oldestFirst ? filteredMessages : filteredMessages.toReversed());

  /** @param {string} prompt */
  async function sendPrompt(prompt) {
    sendError = "";
    try {
      await agentsPromptsCreate(agentId, { prompt });
    } catch (problem) {
      sendError = errorMessageOf(problem);
      return false;
    }
    // The agent writes the prompt to its transcript as it reads it.
    await messages.reload();
    return true;
  }

  /** @param {File} file */
  async function attachFile(file) {
    const saved = await agentsPromptFilesCreate(agentId, {
      media_type: file.type,
      data_base64: await readFileAsBase64(file),
      file_name: file.name,
    });
    return saved.path;
  }
</script>

{#snippet promptForm()}
  <div class={[view.pinned && (view.promptBelow ? "pinned-bottom" : "pinned-top")]}>
    <ErrorMessage message={sendError} />
    <PromptForm
      {agentId}
      disabled={promptDisabledReason !== ""}
      disabledReason={promptDisabledReason}
      large={view.large}
      onSend={sendPrompt}
      onAttachFile={attachFile}
    >
      {#snippet controls()}
        <AgentMessagesControls {view} />
      {/snippet}
    </PromptForm>
  </div>
{/snippet}

<ProjectsSectionPage
  title={agent.value?.name ?? t`Agent`}
  backHref={projectsAgentsIndexUrl(pathParams().id)}
  description={t`The agent's status and the messages it writes as it works. A prompt sent here is typed into its terminal. Refreshes every 2 seconds.`}
>
  {#snippet actions()}
    {#if review}
      <Button href={projectsCodeReviewsShowUrl(pathParams().id, review.id)}>{t`Open the review`}</Button>
    {/if}
  {/snippet}
  {#snippet children()}
    <ErrorMessage message={agent.error} />
    {#if agent.value}
      <AgentStatusBar
        agent={agent.value}
        status={messages.value?.status ?? null}
        contextPercent={transcript?.context_usage?.percent_used ?? null}
        model={transcript?.model ?? null}
        onstopped={() => navigateToUrl(projectsAgentsIndexUrl(pathParams().id))}
        oncontinued={() => Promise.all([agent.reload(), messages.reload()])}
      />
    {/if}
    <div class="mt-4 flex items-center justify-between gap-3">
      <div class="flex min-w-0 items-center gap-3">
        <Heading>{t`Chat`}</Heading>
        {#if transcript}
          <Text as="span" tone="muted" size="sm">
            {view.filter === "all"
              ? ngettext(msgid`${totalCount} message`, `${totalCount} messages`, totalCount)
              : ngettext(msgid`${shownCount} of ${totalCount} message`, `${shownCount} of ${totalCount} messages`, totalCount)}
          </Text>
        {/if}
        <InfoPopover title={t`What the chat holds, and how prompts are sent`}>
          {#if transcript}
            <AgentMessagesSummary {transcript} />
          {:else}
            {t`Read from the transcript the agent writes as it works, once it has one.`}
          {/if}
          <p class="mt-2">
            {t`A prompt is typed into the agent's tmux pane or Rex terminal, then Enter, as if you typed it there. Nothing is sent until you press Enter or Send, and Shift+Enter starts a new line. A pasted, dropped or attached file is saved in the project's artifacts directory and its path put in the prompt, for the agent to read.`}
          </p>
        </InfoPopover>
      </div>
      <Button variant="ghost" size="sm" disabled={refreshing} onclick={refresh}>
        <Icon name="hero-arrow-path-micro" class="size-4" />
        {t`Refresh`}
      </Button>
    </div>
    <ErrorMessage message={messages.error} />
    {#if !view.promptBelow}{@render promptForm()}{/if}
    {#if transcript?.messages.length}
      <div class="flex flex-col gap-3" style:zoom={fontScale}>
        {#each shownMessages as message (message.id)}
          <AgentMessage {message} hasToolResults={transcript.has_tool_results} />
        {/each}
      </div>
    {:else if messages.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No messages yet.`}</Text>
        <Text tone="muted">{t`The agent's messages show here once it writes its transcript, after the first prompt.`}</Text>
      </Panel>
    {/if}
    {#if view.promptBelow}{@render promptForm()}{/if}
  {/snippet}
</ProjectsSectionPage>

<style>
  /* Pinned, the prompt box stays in view while the messages scroll under
     it: below the app's header, which scrolls away on small windows, or
     above the bottom bar. */
  .pinned-top {
    position: sticky;
    top: calc(var(--app-header-inset-top) + var(--app-header-height) + 0.5rem);
    z-index: 5;
  }

  .pinned-bottom {
    position: sticky;
    bottom: calc(var(--bottom-bar-height) + 0.5rem);
    z-index: 5;
  }

  @media (width < 40rem) {
    .pinned-top {
      top: calc(env(safe-area-inset-top, 0px) + 0.5rem);
    }
  }
</style>
