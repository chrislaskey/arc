// What the Plans pages share: a plan's entry point, the address of each
// of its files, the address a link in a line's HTML leads to, and the id
// of a line on the page, see core/src/app/plans_files.rs.
import { projectsArtifactsShowUrl, projectsPlansFilesShowUrl, projectsPlansShowUrl } from "../../../lib/routes.js";

/** A plan's entry point, in its folder. */
export const PLAN_FILE = "plan.md";

/** How a link in a line's HTML names a file of the plan. */
const PLAN_FILE_LINK_PREFIX = "#plan-file:";
/** How a link in a line's HTML names another artifact. */
const ARTIFACT_LINK_PREFIX = "#plan-artifact:";

/**
 * The page of a file of the plan: plan.md's own page, or a file's.
 * @param {string} projectId
 * @param {string} plan
 * @param {string} path from the plan's folder
 */
export function planFileUrl(projectId, plan, path) {
  return path === PLAN_FILE ? projectsPlansShowUrl(projectId, plan) : projectsPlansFilesShowUrl(projectId, plan, path);
}

/**
 * The page a link in a line's HTML opens, or null for a link elsewhere,
 * which the browser follows.
 * @param {string} projectId
 * @param {string} plan
 * @param {string} href the link's address as the HTML has it
 */
export function planLinkUrl(projectId, plan, href) {
  if (href.startsWith(PLAN_FILE_LINK_PREFIX)) return planFileUrl(projectId, plan, href.slice(PLAN_FILE_LINK_PREFIX.length));
  if (href.startsWith(ARTIFACT_LINK_PREFIX)) return projectsArtifactsShowUrl(projectId, href.slice(ARTIFACT_LINK_PREFIX.length));
  return null;
}

/**
 * The id of a line's element on the page, to scroll to it.
 * @param {number} number the line's number in its file
 */
export function planLineElementId(number) {
  return `plan-line-${number}`;
}
