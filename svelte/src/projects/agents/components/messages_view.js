// How an agent's page lays out its messages and prompt box, kept in this
// device's localStorage under `agents-messages-view`, the same for every
// agent: a choice of this screen. From Code Reviewer's session page.
import { t } from "ttag";

const KEY = "agents-messages-view";

/**
 * @typedef {Object} MessagesView
 * @property {boolean} pinned the prompt box stays in view while the messages scroll
 * @property {boolean} large the prompt box is tall, for a long prompt
 * @property {boolean} promptAtTop the prompt box is above the messages, not below them
 * @property {boolean} newestFirst the newest message is at the top
 * @property {"all" | "last" | "yours"} filter which messages show, see message_filters.js
 * @property {"small" | "medium" | "large" | "extra_large"} fontSize the size of the messages' text
 */

/** @type {MessagesView} */
const DEFAULT_VIEW = { pinned: false, large: false, promptAtTop: true, newestFirst: true, filter: "all", fontSize: "medium" };

/** The sizes to choose from, each with the scale of the messages' text. */
export function messagesFontSizes() {
  return [
    { value: "small", label: t`Small`, scale: 0.9 },
    { value: "medium", label: t`Medium`, scale: 1 },
    { value: "large", label: t`Large`, scale: 1.2 },
    { value: "extra_large", label: t`Extra large`, scale: 1.45 },
  ];
}

/** @returns {MessagesView} */
export function messagesViewGet() {
  try {
    const saved = JSON.parse(window.localStorage.getItem(KEY) ?? "{}");
    return { ...DEFAULT_VIEW, ...(saved && typeof saved === "object" ? saved : {}) };
  } catch {
    return { ...DEFAULT_VIEW };
  }
}

/** @param {MessagesView} view */
export function messagesViewUpdate(view) {
  try {
    window.localStorage.setItem(KEY, JSON.stringify(view));
  } catch {
    // Keeping the view is a convenience only.
  }
}
