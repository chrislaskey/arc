// The breadcrumbs in the app's header, from the page's path: every level
// above the page, each a link, then the page itself. A page with none
// shows only the app's name. Inside a project, the project's name links
// to its overview, and the open section follows it:
// `Projects › Sign-in providers › Agents`. A page inside a section
// follows that: `… › Agents › New agent`, or the agent's name on its
// page, once loaded, Review on a review's page, an artifact's file
// name on its page, or a plan's folder name, then a plan's file's name
// or Review. The project's name
// has a switcher beside it, to other projects, and so does an agent's
// name, to the project's other agents (components/ProjectsSwitcher.svelte,
// components/AgentsSwitcher.svelte).

import { t } from "ttag";
import {
  HOME_PATH,
  PROJECTS_NEW_PATH,
  PUBLIC_HOME_PATH,
  SETTINGS_INDEX_PATH,
  homeUrl,
  projectsAgentsNewUrl,
  projectsAgentsShowUrl,
  projectsPlansShowUrl,
  projectsShowUrl,
} from "../routes.js";
import { projectIdOfPath, projectSections } from "./project_sections.js";

/**
 * @typedef {{ kind: "projects", projectId: string } | { kind: "agents", projectId: string, agentId: string }} Switcher
 * @typedef {{ label: string, href?: string, switcher?: Switcher }} Breadcrumb
 */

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
  /** @type {Switcher} */
  const projectsSwitcher = { kind: "projects", projectId };
  if (pathname === overview) return [projects, { label: name, switcher: projectsSwitcher }];
  const projectCrumb = { label: name, href: overview, switcher: projectsSwitcher };
  const section = projectSections(projectId).find(({ id, opens }) => id !== "project" && opens(pathname));
  if (!section) return [projects, projectCrumb];
  if (pathname === section.href) return [projects, projectCrumb, { label: section.label }];
  const sectionCrumb = { label: section.label, href: section.href };
  return [projects, projectCrumb, sectionCrumb, ...sectionPages(pathname, projectId, agent)];
}

/**
 * The crumbs of a page inside a project's section, none for the
 * section's own page. A plan's file is under its plan.
 * @param {string} pathname
 * @param {string} projectId
 * @param {{id: string, name: string} | null} agent
 * @returns {Breadcrumb[]}
 */
function sectionPages(pathname, projectId, agent) {
  const planFile = pathname.match(/^\/projects\/[^/]+\/plans\/([^/]+)\/files\/(?:.*\/)?([^/]+)$/);
  if (planFile) {
    const plan = decodeURIComponent(planFile[1]);
    return [{ label: plan, href: projectsPlansShowUrl(projectId, plan) }, { label: decodeURIComponent(planFile[2]) }];
  }
  const planReview = pathname.match(/^\/projects\/[^/]+\/plans\/([^/]+)\/reviews\/[^/]+$/);
  if (planReview) {
    const plan = decodeURIComponent(planReview[1]);
    return [{ label: plan, href: projectsPlansShowUrl(projectId, plan) }, { label: t`Review` }];
  }
  const plan = pathname.match(/^\/projects\/[^/]+\/plans\/([^/]+)$/);
  if (plan) return [{ label: decodeURIComponent(plan[1]) }];
  const page = sectionPage(pathname, projectId, agent);
  return page ? [page] : [];
}

/**
 * The crumb of a page inside a project's section, or null for none. An
 * agent's has the switcher to the project's other agents, once loaded.
 * @param {string} pathname
 * @param {string} projectId
 * @param {{id: string, name: string} | null} agent
 * @returns {Breadcrumb | null}
 */
function sectionPage(pathname, projectId, agent) {
  if (pathname === projectsAgentsNewUrl(projectId)) return { label: t`New agent` };
  if (/^\/projects\/[^/]+\/code\/reviews\/[^/]+$/.test(pathname)) return { label: t`Review` };
  const artifact = pathname.match(/^\/projects\/[^/]+\/artifacts\/(?:.*\/)?([^/]+)$/);
  if (artifact) return { label: decodeURIComponent(artifact[1]) };
  if (/^\/projects\/[^/]+\/agents\/[^/]+$/.test(pathname)) {
    if (agent && pathname === projectsAgentsShowUrl(projectId, agent.id)) {
      return { label: agent.name, switcher: { kind: "agents", projectId, agentId: agent.id } };
    }
    return { label: t`Agent` };
  }
  return null;
}
