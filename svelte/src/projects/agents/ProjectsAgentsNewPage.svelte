<!-- The New agent page, at /projects/:id/agents/new: the agent, claude
     or codex, its name, optional, and its terminal, Rex when the server
     has it, else tmux. Create starts the terminal in the project's
     worktree on the server's machine, with a PORT of its own, and types
     the agent's command into it (core/src/app/agents.rs), then opens the
     agent's page. -->
<script>
  import { t } from "ttag";
  import { agentsCreate, agentsTerminalsList } from "../../lib/core/index.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { navigateToUrl, pathParams } from "../../lib/router.js";
  import { projectsAgentsIndexUrl, projectsAgentsShowUrl } from "../../lib/routes.js";
  import { Button, ErrorMessage, Input, Label, Panel, Select, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";

  /** @type {{name: string, agent: "claude" | "codex", terminal: "tmux" | "rex"}} */
  let agent = $state({ name: "", agent: "claude", terminal: "tmux" });

  const terminals = loaded(async () => {
    const found = await agentsTerminalsList();
    agent.terminal = found[0] ?? "tmux";
    return found;
  });
  let creating = $state(false);
  let error = $state("");

  /** @param {SubmitEvent} event */
  async function submit(event) {
    event.preventDefault();
    creating = true;
    try {
      const projectId = pathParams().id;
      const created = await agentsCreate(projectId, { name: agent.name, agent: agent.agent, terminal: agent.terminal });
      await navigateToUrl(projectsAgentsShowUrl(projectId, created.id));
    } catch (problem) {
      error = errorMessageOf(problem);
      creating = false;
    }
  }
</script>

<ProjectsSectionPage
  title={t`New agent`}
  backHref={projectsAgentsIndexUrl(pathParams().id)}
  description={t`Starts a coding agent in a terminal of its own, in the project's worktree, then opens its page.`}
>
  {#snippet children()}
    <Panel as="section" class="max-w-2xl">
    <form class="flex flex-col gap-4" onsubmit={submit}>
      <Label text={t`Agent`}>
        <Select bind:value={agent.agent} required>
          <!-- untranslated: a program's name -->
          <option value="claude">claude</option>
          <!-- untranslated: a program's name -->
          <option value="codex">codex</option>
        </Select>
      </Label>
      <Label text={t`Name`}>
        <Input bind:value={agent.name} placeholder={t`Review for bugs`} />
        <Text tone="muted" size="sm">{t`Optional. Left blank, it is named after the agent and a number, such as ${agent.agent} 1.`}</Text>
      </Label>
      <Label text={t`Terminal`}>
        <ErrorMessage message={terminals.error} />
        <Select bind:value={agent.terminal} required>
          {#each terminals.value ?? ["tmux"] as terminal (terminal)}
            <!-- untranslated: a program's name -->
            <option value={terminal}>{terminal === "rex" ? "Rex" : "tmux"}</option>
          {/each}
        </Select>
        <Text tone="muted" size="sm">
          {t`It runs in the project's worktree, with a PORT of its own for the servers it starts.`}
        </Text>
      </Label>

      <ErrorMessage message={error} />

      <div class="flex justify-end gap-2">
        <Button variant="ghost" href={projectsAgentsIndexUrl(pathParams().id)}>{t`Cancel`}</Button>
        <Button variant="primary" type="submit" disabled={creating}>{creating ? t`Starting…` : t`Start agent`}</Button>
      </div>
    </form>
    </Panel>
  {/snippet}
</ProjectsSectionPage>
