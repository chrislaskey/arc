// A project's agents with the live status of each, as the Agents page
// and the project's overview show them, asked of the server together.
import { agentsList, agentsStatusesList } from "../core/index.js";

/** How often a page showing agents asks again for their status. */
export const AGENTS_REFRESH_MS = 2000;

/**
 * @typedef {import("../core/http-api.js").Agent} Agent
 * @typedef {import("../core/http-api.js").AgentLiveStatus} AgentLiveStatus
 * @typedef {{agent: Agent, status: AgentLiveStatus | null}} AgentWithStatus
 */

/**
 * The project's agents, newest first, each with its status.
 * @param {string} projectId
 * @returns {Promise<AgentWithStatus[]>}
 */
export async function agentsWithStatusesList(projectId) {
  const [agents, statuses] = await Promise.all([agentsList(projectId), agentsStatusesList(projectId)]);
  return agents.map((agent) => ({ agent, status: statuses.find(({ agent_id }) => agent_id === agent.id) ?? null }));
}
