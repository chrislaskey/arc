// What the Code page's reviews share: a review's name, a comment's
// element id, and where each comment goes in a file's lines. See
// core/src/app/reviews.rs.
import { t } from "ttag";

/** @typedef {import("../../../lib/core/http-api.js").Review} Review */
/** @typedef {import("../../../lib/core/http-api.js").ReviewComment} ReviewComment */
/** @typedef {import("../../../lib/core/http-api.js").ReviewWithComments} ReviewWithComments */

/**
 * What a review is called, `Review 3`. Called as the page draws.
 * @param {Review} review
 */
export function reviewName(review) {
  const number = review.number;
  return t`Review ${number}`;
}

/**
 * The element id of a comment's box, which the Reviews panel scrolls to.
 * @param {string} id
 */
export function reviewCommentElementId(id) {
  return `review-comment-${id}`;
}

/**
 * The file's name, the last part of its path.
 * @param {string} path
 */
export function fileName(path) {
  return path.split("/").pop() ?? path;
}

/**
 * The comments on the file that aren't resolved, and the revealed one
 * even when it is, each with its review, split into those under a line
 * the file shows, by the line, and the rest, shown after the file's
 * lines.
 * @param {ReviewWithComments[]} reviews
 * @param {string} path
 * @param {Set<number>} shownLines the new side's line numbers the file shows
 * @param {string | null} revealedCommentId
 */
export function commentsInFile(reviews, path, shownLines, revealedCommentId) {
  /** @type {Map<number, {comment: ReviewComment, review: Review}[]>} */
  const byLine = new Map();
  /** @type {{comment: ReviewComment, review: Review}[]} */
  const elsewhere = [];
  for (const { review, comments } of reviews) {
    for (const comment of comments) {
      if (comment.path !== path || (comment.resolved_at && comment.id !== revealedCommentId)) continue;
      const placed = { comment, review };
      if (shownLines.has(comment.end_line)) {
        byLine.set(comment.end_line, [...(byLine.get(comment.end_line) ?? []), placed]);
      } else {
        elsewhere.push(placed);
      }
    }
  }
  return { byLine, elsewhere };
}

const READ_KEY_PREFIX = "arc.reviews.comments.read.";

/**
 * How many of the agent's answers to the comment the person has read,
 * kept on this device.
 * @param {string} commentId
 */
export function reviewCommentReadCountGet(commentId) {
  return Number(localStorage.getItem(READ_KEY_PREFIX + commentId) ?? 0);
}

/**
 * Keeps how many of the comment's answers the person has read.
 * @param {string} commentId
 * @param {number} count
 */
export function reviewCommentReadCountUpdate(commentId, count) {
  localStorage.setItem(READ_KEY_PREFIX + commentId, String(count));
}
