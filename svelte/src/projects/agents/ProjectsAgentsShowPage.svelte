<!-- An agent's page, at /projects/:id/agents/:agent_id: its status bar,
     then its messages, read from its transcript on the server's machine
     (core/src/app/agents_messages.rs), asked again every 2 seconds while
     the page is visible, and below them the prompt form, which types the
     prompt into the agent's terminal (core/src/app/agents_prompts.rs);
     images pasted into it are saved in the project's artifacts directory
     (core/src/app/agents_prompt_images.rs). Stop, in the status bar,
     opens the project's agents once the agent is stopped. -->
<script>
  import { t } from "ttag";
  import { agentsMessagesList, agentsPromptImagesCreate, agentsPromptsCreate } from "../../lib/core/index.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { navigateToUrl, pathParams } from "../../lib/router.js";
  import { projectsAgentsIndexUrl } from "../../lib/routes.js";
  import { currentAgentLoad } from "../../lib/arc/current_agent.svelte.js";
  import { AGENTS_REFRESH_MS } from "../../lib/arc/agents_with_statuses.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import { ErrorMessage, Panel, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";
  import AgentMessage from "./components/AgentMessage.svelte";
  import AgentStatusBar from "./components/AgentStatusBar.svelte";
  import PromptForm from "./components/PromptForm.svelte";
  import { readFileAsBase64 } from "./components/prompt_images.js";

  const agentId = pathParams().agent_id;
  const agent = loaded(() => currentAgentLoad(agentId), { table: "app_agents" });
  const messages = loaded(() => agentsMessagesList(agentId), { table: "app_agents" });

  $effect(() => repeatWhileVisible(messages.reload, AGENTS_REFRESH_MS));

  let transcript = $derived(messages.value?.transcript ?? null);
  let liveStatus = $derived(messages.value?.status.status);
  let promptDisabledReason = $derived(
    liveStatus === "stopped" ? t`The agent's terminal is gone. Continue starts a new one.` : liveStatus === "no_agent" ? t`The agent isn't running in its terminal.` : "",
  );
  let sendError = $state("");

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
  async function attachImage(file) {
    const image = await agentsPromptImagesCreate(agentId, { media_type: file.type, data_base64: await readFileAsBase64(file) });
    return image.path;
  }
</script>

<ProjectsSectionPage title={agent.value?.name ?? t`Agent`}>
  {#snippet children()}
    <ErrorMessage message={agent.error} />
    {#if agent.value}
      <AgentStatusBar
        agent={agent.value}
        status={messages.value?.status ?? null}
        contextPercent={transcript?.context_usage?.percent_used ?? null}
        onstopped={() => navigateToUrl(projectsAgentsIndexUrl(pathParams().id))}
        oncontinued={() => Promise.all([agent.reload(), messages.reload()])}
      />
    {/if}
    <ErrorMessage message={messages.error} />
    {#if transcript?.messages.length}
      <div class="flex flex-col gap-3">
        {#each transcript.messages as message (message.id)}
          <AgentMessage {message} hasToolResults={transcript.has_tool_results} />
        {/each}
      </div>
    {:else if messages.value}
      <Panel class="items-center py-10 text-center">
        <Text>{t`No messages yet.`}</Text>
        <Text tone="muted">{t`The agent's messages show here once it writes its transcript, after the first prompt.`}</Text>
      </Panel>
    {/if}
    <ErrorMessage message={sendError} />
    <PromptForm {agentId} disabled={promptDisabledReason !== ""} disabledReason={promptDisabledReason} onSend={sendPrompt} onAttachImage={attachImage} />
  {/snippet}
</ProjectsSectionPage>
