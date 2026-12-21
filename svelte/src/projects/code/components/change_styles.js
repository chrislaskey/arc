// What happened to a file, by colour and sign, as in Code Reviewer's
// change_styles.js. Every class name is written out in full so Tailwind
// finds it.
import { t } from "ttag";

/** @typedef {"added" | "modified" | "removed" | "renamed"} ChangeKind */

export const CHANGE_STYLES = {
  added: { dot: "bg-success" },
  modified: { dot: "bg-warning" },
  removed: { dot: "bg-error" },
  renamed: { dot: "bg-info" },
};

/**
 * What a change is called, `added`.
 * @param {ChangeKind} kind
 */
export function changeLabel(kind) {
  if (kind === "added") return t`added`;
  if (kind === "modified") return t`modified`;
  if (kind === "removed") return t`removed`;
  if (kind === "renamed") return t`renamed`;
  return kind;
}

/**
 * The element id of a file's section, which the files panel scrolls to.
 * @param {number} index
 */
export function codeFileElementId(index) {
  return `code-file-${index}`;
}
