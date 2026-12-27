// A project's sections, each a page under /projects/:id: Project (its
// overview), Plans, Agents, Code and Artifacts. The gutter shows them as tiles
// inside a project, and the breadcrumbs name the open one, see
// docs/suggestions/arc-projects-and-review.md.
import { t } from "ttag";
import {
  PROJECTS_NEW_PATH,
  projectsAgentsIndexUrl,
  projectsArtifactsIndexUrl,
  projectsCodeShowUrl,
  projectsPlansIndexUrl,
  projectsShowUrl,
} from "../routes.js";

/** @typedef {{ id: string, label: string, icon: string, href: string, opens: (pathname: string) => boolean }} ProjectSection */

/**
 * The id of the project a path is in, or "" outside one.
 * @param {string} pathname
 */
export function projectIdOfPath(pathname) {
  if (pathname === PROJECTS_NEW_PATH) return "";
  const match = pathname.match(/^\/projects\/([^/]+)/);
  return match ? decodeURIComponent(match[1]) : "";
}

/**
 * The project's sections, in the gutter's order. Called as the page
 * draws, so the labels are translated.
 * @param {string} id
 * @returns {ProjectSection[]}
 */
export function projectSections(id) {
  const overview = projectsShowUrl(id);
  /** @param {string} href */
  const opensUnder = (href) => (/** @type {string} */ pathname) => pathname === href || pathname.startsWith(`${href}/`);
  return [
    {
      id: "project",
      label: t`Project`,
      icon: "hero-folder",
      href: overview,
      opens: (pathname) => pathname === overview,
    },
    {
      id: "plans",
      label: t`Plans`,
      icon: "hero-clipboard-document-list",
      href: projectsPlansIndexUrl(id),
      opens: opensUnder(projectsPlansIndexUrl(id)),
    },
    {
      id: "agents",
      label: t`Agents`,
      icon: "hero-chat-bubble-left-right",
      href: projectsAgentsIndexUrl(id),
      opens: opensUnder(projectsAgentsIndexUrl(id)),
    },
    {
      id: "code",
      label: t`Code`,
      icon: "hero-code-bracket",
      href: projectsCodeShowUrl(id),
      opens: opensUnder(projectsCodeShowUrl(id)),
    },
    {
      id: "artifacts",
      label: t`Artifacts`,
      icon: "hero-photo",
      href: projectsArtifactsIndexUrl(id),
      opens: opensUnder(projectsArtifactsIndexUrl(id)),
    },
  ];
}
