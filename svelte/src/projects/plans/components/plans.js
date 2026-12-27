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

/** @typedef {import("../../../lib/core/http-api.js").ReviewWithComments} ReviewWithComments */
/** @typedef {import("../../../lib/arc/reviews/reviews.js").PlacedComment} PlacedComment */

/**
 * The comments on the file that aren't resolved, and the revealed one even
 * when it is, each with its review and where its line is now, by the line
 * they show under: the last line shown at or before the comment's, which
 * is a block's first line for a line inside a code block or a table, or
 * the first line when it is before every line.
 * @param {ReviewWithComments[]} reviews
 * @param {string} path the file, from the plan's folder
 * @param {number[]} lineNumbers the numbers of the lines shown, in order
 * @param {string | null} revealedCommentId
 * @returns {Map<number, PlacedComment[]>}
 */
export function commentsByLine(reviews, path, lineNumbers, revealedCommentId) {
  /** @type {Map<number, PlacedComment[]>} */
  const byLine = new Map();
  if (lineNumbers.length === 0) return byLine;
  for (const { review, comments, places } of reviews) {
    for (const comment of comments) {
      if (comment.path !== path || (comment.resolved_at && comment.id !== revealedCommentId)) continue;
      const place = places.find((found) => found.comment_id === comment.id) ?? null;
      const line = place?.line ?? comment.line;
      const shownAt = lineNumbers.findLast((number) => number <= line) ?? lineNumbers[0];
      byLine.set(shownAt, [...(byLine.get(shownAt) ?? []), { comment, review, place }]);
    }
  }
  return byLine;
}
