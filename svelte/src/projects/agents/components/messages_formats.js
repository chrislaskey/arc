// An agent's messages' numbers and times in short form, for the summary
// of its messages (AgentMessagesSummary). From Code Reviewer's
// sessions/formatting.js.
import { t } from "ttag";

/** The agents' names, by the program a transcript says wrote it. */
export const AGENT_PROGRAM_NAMES = { claude: "Claude Code", codex: "Codex" };

/**
 * How long ago, like "5m ago".
 * @param {number} milliseconds
 */
export function timeAgo(milliseconds) {
  const seconds = Math.max(0, Math.round((Date.now() - milliseconds) / 1000));
  if (seconds < 60) return t`${seconds}s ago`;
  const minutes = Math.round(seconds / 60);
  if (seconds < 3600) return t`${minutes}m ago`;
  const hours = Math.round(seconds / 3600);
  if (seconds < 86400) return t`${hours}h ago`;
  const days = Math.round(seconds / 86400);
  return t`${days}d ago`;
}

/**
 * A token count, like "80k" or "1M".
 * @param {number} tokens
 */
export function tokenCount(tokens) {
  if (tokens >= 1_000_000) return `${Number((tokens / 1_000_000).toFixed(1))}M`;
  if (tokens >= 1000) return `${Math.round(tokens / 1000)}k`;
  return String(tokens);
}

/**
 * How full the context window is, like "80k of 1M tokens (9%)".
 * @param {{used_tokens: number, window_tokens: number | null, percent_used: number | null}} usage
 */
export function contextUsageText({ used_tokens, window_tokens, percent_used }) {
  const used = tokenCount(used_tokens);
  if (window_tokens == null) return t`${used} tokens`;
  const window = tokenCount(window_tokens);
  return t`${used} of ${window} tokens (${percent_used}%)`;
}
