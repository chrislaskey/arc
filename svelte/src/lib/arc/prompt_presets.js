// The preset prompts: clicking one fills a prompt box, ready to edit and
// send. Each is shown in the sections it names: Agents (an agent's prompt
// box), Code (a review's note), Artifacts and Plans (New plan, and a plan
// review's note). They are kept in the current community's settings,
// edited at /settings/presets/edit (core/src/app/community_settings.rs).
// Until then, the ones Arc ships: the mockup's seed
// (docs/mockups/arc-flows/index.html) in Agents, Code and Artifacts, and
// the planning sessions in Plans. Saved settings with none in Plans, as
// saved before Plans had presets, get the shipped Plans ones. They are
// made as the page draws, so the text is translated.
import { t } from "ttag";
import { communitiesGet } from "../core/index.js";
import { currentCommunityIdGet } from "../current_community.svelte.js";

/** @typedef {"agents" | "code" | "artifacts" | "plans"} PromptPresetSection */
/** @typedef {{ name: string, prompt: string, sections: PromptPresetSection[] }} PromptPreset */

/** @type {PromptPresetSection[]} */
export const PROMPT_PRESET_SECTIONS = ["agents", "code", "artifacts", "plans"];

/**
 * A section's name, as the page draws.
 * @param {PromptPresetSection} section
 */
export function promptPresetSectionLabel(section) {
  if (section === "agents") return t`Agents`;
  if (section === "code") return t`Code`;
  if (section === "artifacts") return t`Artifacts`;
  return t`Plans`;
}

/** @returns {PromptPreset[]} */
export function promptPresetsShipped() {
  return [...promptPresetsShippedForCode(), ...promptPresetsShippedForPlans()];
}

/** @returns {PromptPreset[]} */
function promptPresetsShippedForCode() {
  /** @type {PromptPresetSection[]} */
  const sections = ["agents", "code", "artifacts"];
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
 * The planning sessions, shown in Plans alone. How a plan's files are
 * written is not here: Arc tells every agent (core/src/app/agents.rs).
 * @returns {PromptPreset[]}
 */
function promptPresetsShippedForPlans() {
  /** @type {PromptPresetSection[]} */
  const sections = ["plans"];
  return [
    {
      name: t`Interview`,
      prompt: t`Interview me about this plan. Ask one question at a time, starting with the ones the others depend on. Record each answer in the plan once I agree, and add each new question as an open item.`,
      sections,
    },
    {
      name: t`Raise questions`,
      prompt: t`Read the plan and list what is still unclear or missing. Add each as an open item under its section, with a detail file saying why it matters. Don't decide anything.`,
      sections,
    },
    {
      name: t`Discuss the open items`,
      prompt: t`Go through the plan's open items one at a time, in the order they can be answered. For each, give the options, their trade-offs and your recommendation, then wait for my answer before recording it.`,
      sections,
    },
    {
      name: t`Write the build plan`,
      prompt: t`Write the build plan: small numbered steps an agent can follow exactly, each with the decisions it relies on and how to check it. Ask me first about anything still open that a step needs.`,
      sections,
    },
    {
      name: t`Cold read`,
      prompt: t`Read the plan as someone new to it. List what is unclear, contradicts itself or is missing, with the file and line of each. Don't change the files.`,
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
  /** @type {PromptPreset[] | undefined} */
  const saved = settings?.prompt_presets;
  if (!saved) return promptPresetsShipped();
  if (saved.some(({ sections }) => sections.includes("plans"))) return saved;
  return [...saved, ...promptPresetsShippedForPlans()];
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
