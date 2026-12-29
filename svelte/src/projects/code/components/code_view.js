// How the Code page shows its files, kept in this device's localStorage
// under `code-view`, the same for every project: the size of the code's
// text. As the Agents page keeps its view (agents/components/messages_view.js).
import { t } from "ttag";

const KEY = "code-view";

/**
 * @typedef {Object} CodeView
 * @property {"small" | "medium" | "large" | "extra_large"} fontSize the size of the code's text
 */

/** @type {CodeView} */
const DEFAULT_VIEW = { fontSize: "medium" };

/** The sizes to choose from, each with the code's text size and line height in pixels. */
export function codeFontSizes() {
  return [
    { value: "small", label: t`Small`, fontSize: 10, lineHeight: 18 },
    { value: "medium", label: t`Medium`, fontSize: 11, lineHeight: 20 },
    { value: "large", label: t`Large`, fontSize: 13, lineHeight: 22 },
    { value: "extra_large", label: t`Extra large`, fontSize: 15, lineHeight: 25 },
  ];
}

/** @returns {CodeView} */
export function codeViewGet() {
  try {
    const saved = JSON.parse(window.localStorage.getItem(KEY) ?? "{}");
    const known = saved && typeof saved === "object" ? Object.entries(saved).filter(([key]) => key in DEFAULT_VIEW) : [];
    return { ...DEFAULT_VIEW, ...Object.fromEntries(known) };
  } catch {
    return { ...DEFAULT_VIEW };
  }
}

/** @param {CodeView} view */
export function codeViewUpdate(view) {
  try {
    window.localStorage.setItem(KEY, JSON.stringify(view));
  } catch {
    // Keeping the view is a convenience only.
  }
}
