// The preset prompts: clicking one fills a prompt box, ready to edit and
// send. Each is shown in the sections it names: Agents (an agent's prompt
// box), Code (a review's note) and Artifacts. They are kept in the
// current community's settings, edited at /settings/presets/edit
// (core/src/app/community_settings.rs). Until then, the ones Arc ships,
// from the mockup's seed (docs/mockups/arc-flows/index.html), in every
// section. Those are made as the page draws, so the text is translated.
import { t } from "ttag";
import { communitiesGet } from "../core/index.js";
import { currentCommunityIdGet } from "../current_community.svelte.js";

/** @typedef {"agents" | "code" | "artifacts"} PromptPresetSection */
/** @typedef {{ name: string, prompt: string, sections: PromptPresetSection[] }} PromptPreset */

/** @type {PromptPresetSection[]} */
export const PROMPT_PRESET_SECTIONS = ["agents", "code", "artifacts"];

/**
 * A section's name, as the page draws.
 * @param {PromptPresetSection} section
 */
export function promptPresetSectionLabel(section) {
  if (section === "agents") return t`Agents`;
  if (section === "code") return t`Code`;
  return t`Artifacts`;
}

/** @returns {PromptPreset[]} */
export function promptPresetsShipped() {
  const sections = [...PROMPT_PRESET_SECTIONS];
  return [
    {
      name: t`Explain this change`,
      prompt: t`Explain what changed on this branch and why, file by file. Point out anything surprising.`,
      sections,
    },
    {
      name: t`Review for bugs`,
      prompt: t`Review the diff of this branch against main for bugs. List each finding with the file, line and a failure scenario. Don't change any code.`,
      sections,
    },
    {
      name: t`Write tests`,
      prompt: t`Write tests for the code changed on this branch. Run them and tell me what fails.`,
      sections,
    },
    {
      name: t`Summarize for the PR`,
      prompt: t`Write a pull request description for this branch: what changed, why, and how to check it.`,
      sections,
    },
    {
      name: t`Save a screenshot`,
      prompt: t`Run the app, take a screenshot of the page you changed and save it to the artifacts directory.`,
      sections,
    },
  ];
}

/**
 * The current community's settings, or null when there is none.
 * @returns {Promise<Record<string, any> | null>}
 */
export async function promptPresetsSettingsGet() {
  const communityId = await currentCommunityIdGet();
  return communityId
    ? (await communitiesGet(communityId)).row.community.settings
    : null;
}

/**
 * The presets the settings keep, else the ones Arc ships.
 * @param {Record<string, any> | null | undefined} settings
 * @returns {PromptPreset[]}
 */
export function promptPresetsOf(settings) {
  return settings?.prompt_presets ?? promptPresetsShipped();
}

/**
 * The presets shown in the section.
 * @param {Record<string, any> | null | undefined} settings
 * @param {PromptPresetSection} section
 */
export function promptPresetsIn(settings, section) {
  return promptPresetsOf(settings).filter(({ sections }) =>
    sections.includes(section),
  );
}
