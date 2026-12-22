// Which of an agent's messages its page shows. From Code Reviewer's
// chat_filters.js.
import { c, t } from "ttag";

/** The filters to pick from, each labelled and explained. */
export function messageFilters() {
  return [
    { value: "all", label: c("messages").t`All`, explanation: t`Every message, with the notes the agent's CLI writes.` },
    { value: "last", label: t`Last`, explanation: t`Each of your prompts with the agent's final reply to it.` },
    { value: "yours", label: t`Yours`, explanation: t`Only the prompts you wrote.` },
  ];
}

/**
 * A message the person typed, not only tool results passed back to the agent.
 * @param {import("../../../lib/core/http-api.js").Message} message
 */
function isPrompt(message) {
  return message.role === "user" && !message.note && message.parts.some((part) => part.type === "text");
}

/**
 * The messages a filter keeps: `all`; `last`, each prompt with the agent's
 * last message before the next prompt (its final reply); `yours`, the prompts.
 * @param {import("../../../lib/core/http-api.js").Message[]} messages
 * @param {string} filter
 */
export function messagesFilter(messages, filter) {
  if (filter === "yours") return messages.filter(isPrompt);
  if (filter !== "last") return messages;
  const conversation = messages.filter((message) => !message.note);
  return conversation.filter((message, index) => {
    if (isPrompt(message)) return true;
    const next = conversation[index + 1];
    return message.role === "assistant" && (next === undefined || isPrompt(next));
  });
}
