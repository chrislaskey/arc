// The breadcrumbs in the app's header, from the page's path: every level
// above the page, each a link, then the page itself. A page with none
// shows only the app's name. Inside a project, the project's name links
// to its overview, and the open section follows it:
// `Projects › Sign-in providers › Agents`. A page inside a section
// follows that: `… › Agents › New agent`, or the agent's name on its
// page, once loaded, or Review on a review's page.

import { t } from "ttag";
import {
  HOME_PATH,
  PROJECTS_NEW_PATH,
  PUBLIC_HOME_PATH,
  SETTINGS_INDEX_PATH,
  homeUrl,
  projectsAgentsNewUrl,
  projectsAgentsShowUrl,
  projectsShowUrl,
} from "../routes.js";
import { projectIdOfPath, projectSections } from "./project_sections.js";

/** @typedef {{ label: string, href?: string }} Breadcrumb */

/**
 * The breadcrumbs for a path; the last is the page, with no link. Called
 * as the header draws, so the labels are translated.
 * @param {string} pathname
 * @param {{id: string, name: string} | null} project the current project, named once loaded
 * @param {{id: string, name: string} | null} [agent] the current agent, named once loaded
 * @returns {Breadcrumb[]}
 */
export function breadcrumbsFor(pathname, project, agent = null) {
  const projects = { label: t`Projects`, href: homeUrl() };
  switch (pathname) {
    case PUBLIC_HOME_PATH:
    case HOME_PATH:
      return [{ label: projects.label }];
    case PROJECTS_NEW_PATH:
      return [projects, { label: t`New project` }];
    case SETTINGS_INDEX_PATH:
      return [{ label: t`Settings` }];
  }
  const projectId = projectIdOfPath(pathname);
  if (!projectId) return [];
  const name = project?.id === projectId ? project.name : t`Project`;
  const overview = projectsShowUrl(projectId);
  if (pathname === overview) return [projects, { label: name }];
  const section = projectSections(projectId).find(({ id, opens }) => id !== "project" && opens(pathname));
  if (!section) return [projects, { label: name, href: overview }];
  if (pathname === section.href) return [projects, { label: name, href: overview }, { label: section.label }];
  const page = sectionPageLabel(pathname, projectId, agent);
  const sectionCrumb = { label: section.label, href: section.href };
  return page ? [projects, { label: name, href: overview }, sectionCrumb, { label: page }] : [projects, { label: name, href: overview }, sectionCrumb];
}

/**
 * The name of a page inside a project's section, or "" for none.
 * @param {string} pathname
 * @param {string} projectId
 * @param {{id: string, name: string} | null} agent
 */
function sectionPageLabel(pathname, projectId, agent) {
  if (pathname === projectsAgentsNewUrl(projectId)) return t`New agent`;
  if (/^\/projects\/[^/]+\/code\/reviews\/[^/]+$/.test(pathname)) return t`Review`;
  if (/^\/projects\/[^/]+\/agents\/[^/]+$/.test(pathname)) {
    return agent && pathname === projectsAgentsShowUrl(projectId, agent.id) ? agent.name : t`Agent`;
  }
  return "";
}
