<!-- The preset prompts' settings, at /settings/presets/edit: each preset's
     name, its prompt, and the sections it is shown in (Agents, Code,
     Artifacts and Plans, all by default). They are kept in the current community's
     settings, see lib/arc/prompt_presets.js. Until the first save, the
     list starts from the presets Arc ships. -->
<script>
  import { t } from "ttag";
  import { communitiesGet, communitiesSettingsUpdate } from "../../lib/core/index.js";
  import { currentCommunityIdGet } from "../../lib/current_community.svelte.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { settingsIndexUrl } from "../../lib/routes.js";
  import {
    PROMPT_PRESET_SECTIONS,
    promptPresetSectionLabel,
    promptPresetsOf,
  } from "../../lib/arc/prompt_presets.js";
  import { Button, Checkbox, ErrorMessage, Heading, Input, Label, Page, Panel, Text, Textarea } from "../../lib/components/index.js";

  /** @type {Record<string, any>} */
  let settings = $state({});
  let communityId = $state("");
  /** @type {import("../../lib/arc/prompt_presets.js").PromptPreset[]} */
  let presets = $state([]);
  let busy = $state(false);
  let error = $state("");
  let saved = $state(false);

  const community = loaded(async () => {
    const id = await currentCommunityIdGet();
    if (!id) throw new Error(t`Log in to change the presets.`);
    communityId = id;
    settings = (await communitiesGet(id)).row.community.settings;
    presets = promptPresetsOf(settings).map((preset) => ({ ...preset, sections: [...preset.sections] }));
    return id;
  });

  function add() {
    presets.push({ name: "", prompt: "", sections: [...PROMPT_PRESET_SECTIONS] });
    saved = false;
  }

  /** @param {number} index */
  function remove(index) {
    presets.splice(index, 1);
    saved = false;
  }

  /**
   * @param {import("../../lib/arc/prompt_presets.js").PromptPreset} preset
   * @param {import("../../lib/arc/prompt_presets.js").PromptPresetSection} section
   * @param {boolean} shown
   */
  function sectionSet(preset, section, shown) {
    const others = preset.sections.filter((each) => each !== section);
    // Kept in the sections' order, as the checkboxes show them.
    preset.sections = PROMPT_PRESET_SECTIONS.filter((each) => (each === section ? shown : others.includes(each)));
    saved = false;
  }

  /** @param {SubmitEvent} event */
  async function save(event) {
    event.preventDefault();
    busy = true;
    error = "";
    saved = false;
    try {
      const updated = await communitiesSettingsUpdate(communityId, {
        ...settings,
        prompt_presets: presets.map(({ name, prompt, sections }) => ({ name: name.trim(), prompt: prompt.trim(), sections })),
      });
      settings = updated.settings;
      saved = true;
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Page>
  <Heading level={1}>{t`Presets`}</Heading>
  <Text tone="muted">{t`Clicking a preset's name fills the prompt box with its prompt, ready to edit and send. Each shows in the sections checked.`}</Text>
  <ErrorMessage message={community.error} />
  {#if community.value}
    <form class="flex max-w-2xl flex-col gap-4" onsubmit={save}>
      {#each presets as preset, index (index)}
        <Panel>
          <Label text={t`Name`}>
            <Input bind:value={preset.name} oninput={() => (saved = false)} required />
          </Label>
          <Label text={t`Prompt`}>
            <Textarea bind:value={preset.prompt} oninput={() => (saved = false)} rows="3" required />
          </Label>
          <div class="flex flex-wrap items-center gap-4">
            <Text as="span" tone="muted" size="sm">{t`Shown in`}</Text>
            {#each PROMPT_PRESET_SECTIONS as section (section)}
              <Checkbox
                size="sm"
                checked={preset.sections.includes(section)}
                onchange={(/** @type {Event & {currentTarget: HTMLInputElement}} */ event) =>
                  sectionSet(preset, section, event.currentTarget.checked)}
              >
                {promptPresetSectionLabel(section)}
              </Checkbox>
            {/each}
            <Button size="sm" variant="ghost" class="ml-auto" onclick={() => remove(index)}>{t`Remove`}</Button>
          </div>
        </Panel>
      {/each}
      <div>
        <Button onclick={add}>{t`Add a preset`}</Button>
      </div>
      <ErrorMessage message={error} />
      {#if saved}
        <Text tone="muted">{t`Saved.`}</Text>
      {/if}
      <div class="flex justify-end gap-2">
        <Button variant="ghost" href={settingsIndexUrl()}>{t`Back`}</Button>
        <Button variant="primary" type="submit" disabled={busy}>{t`Save`}</Button>
      </div>
    </form>
  {/if}
</Page>
