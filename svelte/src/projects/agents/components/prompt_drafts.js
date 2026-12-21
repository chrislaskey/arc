// An agent's unsent prompt, kept in this device's localStorage so leaving
// the page doesn't lose it. Never sent anywhere; one draft per agent.
// From Code Reviewer.

const KEY_PREFIX = "agents-prompt-draft:";

/** @param {string} agentId */
export function promptDraftGet(agentId) {
  try {
    return window.localStorage.getItem(KEY_PREFIX + agentId) ?? "";
  } catch {
    return "";
  }
}

/**
 * Keeps the prompt, or forgets the draft when it is empty.
 * @param {string} agentId
 * @param {string} prompt
 */
export function promptDraftUpdate(agentId, prompt) {
  try {
    if (prompt === "") window.localStorage.removeItem(KEY_PREFIX + agentId);
    else window.localStorage.setItem(KEY_PREFIX + agentId, prompt);
  } catch {
    // Keeping the draft is a convenience only.
  }
}
