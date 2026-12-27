<!-- The New plan page, at /projects/:id/plans/new: the plan's name, which
     gives its folder, the prompt its agent starts with, filled by a Plans
     preset (lib/arc/prompt_presets.js) or written, and the agent and its
     terminal, as on New agent. Start plan writes the plan's first files
     and starts its agent on the server (core/src/app/plans.rs), then
     opens the agent's page. How a plan's files are written isn't in the
     prompt: Arc tells every agent. -->
<script>
  import { t } from "ttag";
  import { agentsTerminalsList, plansCreate } from "../../lib/core/index.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { navigateToUrl, pathParams } from "../../lib/router.js";
  import { projectsAgentsShowUrl, projectsPlansIndexUrl } from "../../lib/routes.js";
  import { Button, ErrorMessage, Input, Label, Panel, Select, Text, Textarea } from "../../lib/components/index.js";
  import PromptPresets from "../../lib/arc/components/PromptPresets.svelte";
  import ProjectsSectionPage from "../components/ProjectsSectionPage.svelte";

  const projectId = pathParams().id;

  /** @type {import("../../lib/core/http-api.js").PlanNew} */
  let plan = $state({ name: "", prompt: "", agent: "claude", terminal: "tmux" });

  const terminals = loaded(async () => {
    const found = await agentsTerminalsList();
    plan.terminal = found[0] ?? "tmux";
    return found;
  });
  let creating = $state(false);
  let error = $state("");

  /** @param {SubmitEvent} event */
  async function submit(event) {
    event.preventDefault();
    creating = true;
    error = "";
    try {
      const created = await plansCreate(projectId, { ...plan });
      await navigateToUrl(projectsAgentsShowUrl(projectId, created.agent.id));
    } catch (problem) {
      error = errorMessageOf(problem);
      creating = false;
    }
  }
</script>

<ProjectsSectionPage
  title={t`New plan`}
  backHref={projectsPlansIndexUrl(projectId)}
  description={t`Writes the plan's first files, then starts an agent to write the rest with you, and opens its page.`}
>
  {#snippet children()}
    <Panel as="section" class="max-w-2xl">
      <form class="flex flex-col gap-4" onsubmit={submit}>
        <Label text={t`Name`}>
          <Input bind:value={plan.name} placeholder={t`Billing for teams`} required />
          <Text tone="muted" size="sm">{t`The plan's folder is named after it, such as plans/billing-for-teams/.`}</Text>
        </Label>
        <!-- Out of the label, which would hand a click on its text to the first preset. -->
        <PromptPresets section="plans" disabled={creating} onpick={(prompt) => (plan.prompt = prompt)} />
        <Label text={t`Prompt`}>
          <Textarea
            bind:value={plan.prompt}
            rows={8}
            class="resize-y"
            placeholder={t`What the plan is for. A preset says how the session goes; edit it, or write your own.`}
          />
          <Text tone="muted" size="sm">{t`Optional. Left blank, the agent asks what the plan is for.`}</Text>
        </Label>
        <div class="flex gap-4 max-sm:flex-col">
          <Label text={t`Agent`} class="flex-1">
            <Select bind:value={plan.agent} required>
              <!-- untranslated: a program's name -->
              <option value="claude">claude</option>
              <!-- untranslated: a program's name -->
              <option value="codex">codex</option>
            </Select>
          </Label>
          <Label text={t`Terminal`} class="flex-1">
            <Select bind:value={plan.terminal} required>
              {#each terminals.value ?? ["tmux"] as terminal (terminal)}
                <!-- untranslated: a program's name -->
                <option value={terminal}>{terminal === "rex" ? "Rex" : "tmux"}</option>
              {/each}
            </Select>
          </Label>
        </div>
        <ErrorMessage message={terminals.error} />
        <ErrorMessage message={error} />

        <div class="flex justify-end gap-2">
          <Button variant="ghost" href={projectsPlansIndexUrl(projectId)}>{t`Cancel`}</Button>
          <Button variant="primary" type="submit" disabled={creating}>{creating ? t`Starting…` : t`Start plan`}</Button>
        </div>
      </form>
    </Panel>
  {/snippet}
</ProjectsSectionPage>
