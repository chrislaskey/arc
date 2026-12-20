// The breadcrumbs in the app's header, from the page's path: every level
// above the page, each a link, then the page itself. A page with none
// shows only the app's name.

import { t } from "ttag";
import { HOME_PATH, PROJECTS_NEW_PATH, PUBLIC_HOME_PATH, SETTINGS_INDEX_PATH, homeUrl } from "../routes.js";

/** @typedef {{ label: string, href?: string }} Breadcrumb */

/**
 * The breadcrumbs for a path; the last is the page, with no link. Called
 * as the header draws, so the labels are translated.
 * @param {string} pathname
 * @returns {Breadcrumb[]}
 */
export function breadcrumbsFor(pathname) {
  const projects = { label: t`Projects`, href: homeUrl() };
  switch (pathname) {
    case PUBLIC_HOME_PATH:
    case HOME_PATH:
      return [{ label: projects.label }];
    case PROJECTS_NEW_PATH:
      return [projects, { label: t`New project` }];
    case SETTINGS_INDEX_PATH:
      return [{ label: t`Settings` }];
    default:
      return [];
  }
}
