<!-- The row of preset prompts shown in a section (lib/arc/prompt_presets.js):
     clicking one calls `onpick` with its prompt. Nothing shows when the
     section has none. -->
<script>
  import { t } from "ttag";
  import { Button, Text } from "../../components/index.js";
  import { loaded } from "../../loaded.svelte.js";
  import { promptPresetsIn, promptPresetsSettingsGet } from "../prompt_presets.js";

  /**
   * @type {{
   *   section: import("../prompt_presets.js").PromptPresetSection,
   *   disabled?: boolean,
   *   class?: any,
   *   onpick: (prompt: string) => void,
   * }}
   */
  let { section, disabled = false, class: class_, onpick } = $props();

  const settings = loaded(promptPresetsSettingsGet);

  let presets = $derived(settings.loading ? [] : promptPresetsIn(settings.value, section));
</script>

{#if presets.length > 0}
  <div class={["flex items-center gap-1.5 overflow-x-auto pb-0.5", class_]}>
    <Text as="span" tone="muted" size="sm" class="flex-none">{t`Presets`}</Text>
    {#each presets as preset, index (index)}
      <Button size="xs" variant="outline" class="flex-none rounded-full" {disabled} onclick={() => onpick(preset.prompt)}>
        {preset.name}
      </Button>
    {/each}
  </div>
{/if}
