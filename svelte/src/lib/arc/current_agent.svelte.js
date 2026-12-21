// The agent the open page shows, which the header's breadcrumbs name:
// an agent's page loads it with currentAgentLoad(id), as a project's
// pages load the project (current_project.svelte.js).
import { agentsGet } from "../core/index.js";

/** @type {{value: import("../core/http-api.js").Agent | null}} */
export const currentAgent = $state({ value: null });

/**
 * Loads the agent and keeps it as the current one.
 * @param {string} id
 */
export async function currentAgentLoad(id) {
  const agent = await agentsGet(id);
  currentAgent.value = agent;
  return agent;
}
