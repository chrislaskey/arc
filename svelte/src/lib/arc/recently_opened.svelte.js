// The projects, agents and section pages opened in this window, most
// recent first, read from the page's path as it changes (AppNav calls
// recentlyOpenedUpdate). The breadcrumbs' switchers open the previous
// project or agent on a double click, and the gutter's Plans, Agents,
// Code and Artifacts tiles open the page last opened in that section of the
// project, such as an agent's or a review's. Kept only while the window
// is open.
import { projectsAgentsIndexUrl, projectsAgentsNewUrl } from "../routes.js";
import { projectIdOfPath, projectSections } from "./project_sections.js";

/** The sections whose tiles open the page last opened in them. */
const SECTIONS_REMEMBERED = ["plans", "agents", "code", "artifacts"];

/**
 * @type {{projectIds: string[], agentIdsByProject: Record<string, string[]>, sectionUrlsByProject: Record<string, Record<string, string>>}}
 */
export const recentlyOpened = $state({ projectIds: [], agentIdsByProject: {}, sectionUrlsByProject: {} });

/**
 * Notes the project, agent and section page the path opens. A New page
 * is not noted, as it is left once its form is sent.
 * @param {string} pathname
 */
export function recentlyOpenedUpdate(pathname) {
  const projectId = projectIdOfPath(pathname);
  if (!projectId) return;
  recentlyOpened.projectIds = moveToFront(recentlyOpened.projectIds, projectId);
  const section = projectSections(projectId).find(({ id, opens }) => SECTIONS_REMEMBERED.includes(id) && opens(pathname));
  if (section && !pathname.endsWith("/new")) {
    recentlyOpened.sectionUrlsByProject[projectId] = { ...recentlyOpened.sectionUrlsByProject[projectId], [section.id]: pathname };
  }
  const agentId = agentIdOfPath(pathname, projectId);
  if (agentId) {
    recentlyOpened.agentIdsByProject[projectId] = moveToFront(recentlyOpened.agentIdsByProject[projectId] ?? [], agentId);
  }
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
 * The page last opened in the project's section, and the section's own
 * page when none was.
 * @param {string} projectId
 * @param {string} sectionId one of the project's sections, see project_sections.js
 */
export function recentlyOpenedSectionUrl(projectId, sectionId) {
  const remembered = recentlyOpened.sectionUrlsByProject[projectId]?.[sectionId];
  if (remembered) return remembered;
  const section = projectSections(projectId).find(({ id }) => id === sectionId) ?? projectSections(projectId)[0];
  return section.href;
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
