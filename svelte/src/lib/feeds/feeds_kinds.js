// How each kind of feed item reads, and where what it is about links: a
// kind an app adds to a feed (core/src/app/feeds_kinds.rs) is added here
// too. Called as the page draws, so each sentence is in the page's
// language. See docs/design/feeds.md.
import { msgid, ngettext, t } from "ttag";
import { filesShowUrl, postsShowUrl } from "../routes.js";

/** The feeds are shown: false for an app with no kinds of item, so it
 * has no feed icon in the header nor Feed button on a community's page.
 * Off in Arc, whose work is in projects, not feeds. */
export const FEEDS_ENABLED = false;

/** The longest part of a post or a name a sentence quotes. */
const LABEL_LENGTH = 80;

/**
 * @typedef {{kind: string, id: string, label: string | null}} FeedAbout
 * @typedef {{kind: string, id: string, at: string, community_id: string, community_name: string | null, user: {name: string, avatar_url?: string | null} | null, about: FeedAbout | null, fields: Record<string, any>, grouped?: FeedItem[], others_count: number, unseen: boolean}} FeedItem
 */

/**
 * The item as a sentence: who did what, about what.
 * @param {FeedItem} item
 * @returns {string}
 */
export function feedsItemSentence(item) {
  const name = item.user?.name ?? t`Someone`;
  const label = shortened(item.about?.label ?? t`something deleted`);
  const others = item.others_count;
  switch (item.kind) {
    case "post":
      return t`${name} posted “${label}”`;
    case "file":
      return t`${name} added the file ${label}`;
    case "reaction": {
      const reactions = [item, ...(item.grouped ?? [])].map((reaction) => reaction.fields.emoji ?? "📎").join(" ");
      if (others > 0) {
        return ngettext(
          msgid`${name} and ${others} other reacted ${reactions} to “${label}”`,
          `${name} and ${others} others reacted ${reactions} to “${label}”`,
          others,
        );
      }
      return t`${name} reacted ${reactions} to “${label}”`;
    }
    case "comment": {
      const body = shortened(item.fields.body ?? "");
      return t`${name} commented on “${label}”: ${body}`;
    }
    default:
      return t`${name} did something new`;
  }
}

/**
 * The page of what the item is about, if it has one.
 * @param {FeedAbout | null} about
 * @returns {string | undefined}
 */
export function feedsAboutUrl(about) {
  if (about?.kind === "post") return postsShowUrl(about.id);
  if (about?.kind === "file") return filesShowUrl(about.id);
  return undefined;
}

/** @param {string} text */
function shortened(text) {
  const line = text.split("\n")[0];
  return line.length > LABEL_LENGTH ? `${line.slice(0, LABEL_LENGTH - 1)}…` : line;
}
