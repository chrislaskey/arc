// The preset prompts Arc ships, from the mockup's seed
// (docs/mockups/arc-flows/index.html): clicking one fills the prompt box,
// ready to edit and send. Editing them in Settings comes later, see
// docs/suggestions/arc-agents.md. Called as the page draws, so the text
// is translated.
import { t } from "ttag";

/** @typedef {{ name: string, prompt: string }} PromptPreset */

/** @returns {PromptPreset[]} */
export function promptPresets() {
  return [
    {
      name: t`Explain this change`,
      prompt: t`Explain what changed on this branch and why, file by file. Point out anything surprising.`,
    },
    {
      name: t`Review for bugs`,
      prompt: t`Review the diff of this branch against main for bugs. List each finding with the file, line and a failure scenario. Don't change any code.`,
    },
    {
      name: t`Write tests`,
      prompt: t`Write tests for the code changed on this branch. Run them and tell me what fails.`,
    },
    {
      name: t`Summarize for the PR`,
      prompt: t`Write a pull request description for this branch: what changed, why, and how to check it.`,
    },
    {
      name: t`Save a screenshot`,
      prompt: t`Run the app, take a screenshot of the page you changed and save it to the artifacts directory.`,
    },
  ];
}
