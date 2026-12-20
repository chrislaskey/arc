// The breadcrumbs in the app's header, from the page's path: every level
// above the page, each a link, then the page itself. A page with none
// shows only the app's name. Inside a project, the project's name links
// to its overview, and the open section follows it:
// `Projects › Sign-in providers › Agents`.

import { t } from "ttag";
import { HOME_PATH, PROJECTS_NEW_PATH, PUBLIC_HOME_PATH, SETTINGS_INDEX_PATH, homeUrl, projectsShowUrl } from "../routes.js";
import { projectIdOfPath, projectSections } from "./project_sections.js";

/** @typedef {{ label: string, href?: string }} Breadcrumb */

/**
 * The breadcrumbs for a path; the last is the page, with no link. Called
 * as the header draws, so the labels are translated.
 * @param {string} pathname
 * @param {{id: string, name: string} | null} project the current project, named once loaded
 * @returns {Breadcrumb[]}
 */
export function breadcrumbsFor(pathname, project) {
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
  return [projects, { label: name, href: overview }, { label: section.label }];
}
