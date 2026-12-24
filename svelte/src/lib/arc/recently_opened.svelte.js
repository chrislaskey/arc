// The projects and agents opened in this window, most recent first, read
// from the page's path as it changes (AppNav calls recentlyOpenedUpdate).
// The breadcrumbs' switchers open the previous one on a double click, and
// the gutter's Agents tile opens the agents page last opened in the
// project. Kept only while the window is open.
import { projectsAgentsIndexUrl, projectsAgentsNewUrl, projectsAgentsShowUrl } from "../routes.js";
import { projectIdOfPath } from "./project_sections.js";

/**
 * @type {{projectIds: string[], agentIdsByProject: Record<string, string[]>, agentsUrlByProject: Record<string, string>}}
 */
export const recentlyOpened = $state({ projectIds: [], agentIdsByProject: {}, agentsUrlByProject: {} });

/**
 * Notes the project and agent the path opens.
 * @param {string} pathname
 */
export function recentlyOpenedUpdate(pathname) {
  const projectId = projectIdOfPath(pathname);
  if (!projectId) return;
  recentlyOpened.projectIds = moveToFront(recentlyOpened.projectIds, projectId);
  const agentsIndex = projectsAgentsIndexUrl(projectId);
  if (pathname === agentsIndex) {
    recentlyOpened.agentsUrlByProject[projectId] = agentsIndex;
    return;
  }
  const agentId = agentIdOfPath(pathname, projectId);
  if (!agentId) return;
  recentlyOpened.agentsUrlByProject[projectId] = projectsAgentsShowUrl(projectId, agentId);
  recentlyOpened.agentIdsByProject[projectId] = moveToFront(recentlyOpened.agentIdsByProject[projectId] ?? [], agentId);
}

/**
 * The project opened before the current one, of those still listed, or
 * "" for none.
 * @param {string} currentId
 * @param {string[]} listedIds
 */
export function recentlyOpenedPreviousProjectId(currentId, listedIds) {
  return recentlyOpened.projectIds.find((id) => id !== currentId && listedIds.includes(id)) ?? "";
}

/**
 * The project's agent opened before the current one, of those still
 * listed, or "" for none.
 * @param {string} projectId
 * @param {string} currentId
 * @param {string[]} listedIds
 */
export function recentlyOpenedPreviousAgentId(projectId, currentId, listedIds) {
  const agentIds = recentlyOpened.agentIdsByProject[projectId] ?? [];
  return agentIds.find((id) => id !== currentId && listedIds.includes(id)) ?? "";
}

/**
 * The agents page last opened in the project, an agent's or the index,
 * and the index when none was.
 * @param {string} projectId
 */
export function recentlyOpenedAgentsUrl(projectId) {
  return recentlyOpened.agentsUrlByProject[projectId] ?? projectsAgentsIndexUrl(projectId);
}

/**
 * The id of the agent whose page the path is, or "" for another page.
 * @param {string} pathname
 * @param {string} projectId
 */
function agentIdOfPath(pathname, projectId) {
  if (pathname === projectsAgentsNewUrl(projectId)) return "";
  const prefix = `${projectsAgentsIndexUrl(projectId)}/`;
  if (!pathname.startsWith(prefix)) return "";
  const rest = pathname.slice(prefix.length);
  return rest && !rest.includes("/") ? decodeURIComponent(rest) : "";
}

/**
 * @param {string[]} ids
 * @param {string} id
 */
function moveToFront(ids, id) {
  return [id, ...ids.filter((listed) => listed !== id)];
}
