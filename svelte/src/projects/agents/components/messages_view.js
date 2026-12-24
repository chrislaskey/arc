// How an agent's page lays out its messages and prompt box, kept in this
// device's localStorage under `agents-messages-view`, the same for every
// agent: a choice of this screen. From Code Reviewer's session page.
// Every toggle is off by default, so a toggle that is on shows a change:
// by default the prompt box is above the messages, the newest first.
import { t } from "ttag";

const KEY = "agents-messages-view";

/**
 * @typedef {Object} MessagesView
 * @property {boolean} pinned the prompt box stays in view while the messages scroll
 * @property {boolean} large the prompt box is tall, for a long prompt
 * @property {boolean} promptBelow the prompt box is below the messages, not above them
 * @property {boolean} oldestFirst the oldest message is at the top, not the newest
 * @property {"all" | "last" | "yours"} filter which messages show, see message_filters.js
 * @property {"small" | "medium" | "large" | "extra_large"} fontSize the size of the messages' text
 */

/** @type {MessagesView} */
const DEFAULT_VIEW = { pinned: false, large: false, promptBelow: false, oldestFirst: false, filter: "all", fontSize: "medium" };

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
    const known = saved && typeof saved === "object" ? Object.entries(saved).filter(([key]) => key in DEFAULT_VIEW) : [];
    return { ...DEFAULT_VIEW, ...Object.fromEntries(known) };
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
