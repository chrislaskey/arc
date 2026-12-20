<!-- The New agent page, at /projects/:id/agents/new: its name, optional,
     and the agent, claude or codex. Create starts a tmux session in the
     project's worktree on the server's machine, with a PORT of its own,
     and types the agent's command into it (core/src/app/agents.rs), then
     opens the project's agents. Rex comes next, see
     docs/suggestions/arc-agents.md. -->
<script>
  import { t } from "ttag";
  import { agentsCreate } from "../../lib/core/index.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { navigateToUrl, pathParams } from "../../lib/router.js";
  import { projectsAgentsIndexUrl } from "../../lib/routes.js";
  import { Button, ErrorMessage, Input, Label, Select, Text } from "../../lib/components/index.js";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";

  /** @type {{name: string, agent: "claude" | "codex"}} */
  let agent = $state({ name: "", agent: "claude" });
  let creating = $state(false);
  let error = $state("");

  /** @param {SubmitEvent} event */
  async function submit(event) {
    event.preventDefault();
    creating = true;
    try {
      const projectId = pathParams().id;
      await agentsCreate(projectId, { name: agent.name, agent: agent.agent });
      await navigateToUrl(projectsAgentsIndexUrl(projectId));
    } catch (problem) {
      error = errorMessageOf(problem);
      creating = false;
    }
  }
</script>

<ProjectsSectionPage title={t`New agent`}>
  {#snippet children()}
    <form class="flex max-w-2xl flex-col gap-4" onsubmit={submit}>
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
      <Text tone="muted" size="sm">
        {t`It runs in a tmux session in the project's worktree, with a PORT of its own for the servers it starts.`}
      </Text>

      <ErrorMessage message={error} />

      <div class="flex justify-end gap-2">
        <Button variant="ghost" href={projectsAgentsIndexUrl(pathParams().id)}>{t`Cancel`}</Button>
        <Button variant="primary" type="submit" disabled={creating}>{creating ? t`Starting…` : t`Start agent`}</Button>
      </div>
    </form>
  {/snippet}
</ProjectsSectionPage>
