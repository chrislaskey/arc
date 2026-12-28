// The app's pages, each at its path from routes.js: the router (router.js)
// shows them beside the template's own. A page is loaded the first time it
// is visited, so each page's code stays a chunk of its own. Every app
// edits this list, a line per page, and may change where a person lands
// after signing in, pageAfterSignInUrl.
import {
  FILES_EDIT_PATH,
  FILES_INDEX_PATH,
  FILES_NEW_PATH,
  FILES_SHOW_PATH,
  FORUM_INDEX_PATH,
  HOME_PATH,
  POSTS_EDIT_PATH,
  POSTS_INDEX_PATH,
  POSTS_NEW_PATH,
  POSTS_SHOW_PATH,
  PROFILE_EDIT_PATH,
  PROJECTS_AGENTS_INDEX_PATH,
  PROJECTS_AGENTS_NEW_PATH,
  PROJECTS_AGENTS_SHOW_PATH,
  PROJECTS_ARTIFACTS_INDEX_PATH,
  PROJECTS_PLANS_INDEX_PATH,
  PROJECTS_PLANS_NEW_PATH,
  PROJECTS_PLANS_SHOW_PATH,
  PROJECTS_PLANS_FILES_SHOW_PATH,
  PROJECTS_PLANS_REVIEWS_SHOW_PATH,
  PROJECTS_ARTIFACTS_SHOW_PATH,
  PROJECTS_CODE_SHOW_PATH,
  PROJECTS_CODE_REVIEWS_SHOW_PATH,
  PROJECTS_NEW_PATH,
  PROJECTS_SHOW_PATH,
  PUBLIC_HOME_PATH,
  SETTINGS_INDEX_PATH,
  SETTINGS_PROJECTS_EDIT_PATH,
  SETTINGS_PRESETS_EDIT_PATH,
  SETTINGS_QUICK_AGENT_EDIT_PATH,
  SUPPORT_INDEX_PATH,
  homeUrl,
} from "./routes.js";

/** @type {Record<string, () => Promise<unknown>>} */
export const APP_PAGES = {
  [PUBLIC_HOME_PATH]: () => import("../home/HomePage.svelte"),
  [HOME_PATH]: () => import("../home/HomePage.svelte"),
  [PROJECTS_NEW_PATH]: () => import("../projects/ProjectsNewPage.svelte"),
  [PROJECTS_SHOW_PATH]: () => import("../projects/ProjectsShowPage.svelte"),
  [PROJECTS_AGENTS_INDEX_PATH]: () => import("../projects/agents/ProjectsAgentsIndexPage.svelte"),
  [PROJECTS_AGENTS_NEW_PATH]: () => import("../projects/agents/ProjectsAgentsNewPage.svelte"),
  [PROJECTS_AGENTS_SHOW_PATH]: () => import("../projects/agents/ProjectsAgentsShowPage.svelte"),
  [PROJECTS_CODE_SHOW_PATH]: () => import("../projects/code/ProjectsCodeShowPage.svelte"),
  [PROJECTS_CODE_REVIEWS_SHOW_PATH]: () => import("../projects/code/reviews/ProjectsCodeReviewsShowPage.svelte"),
  [PROJECTS_PLANS_INDEX_PATH]: () => import("../projects/plans/ProjectsPlansIndexPage.svelte"),
  [PROJECTS_PLANS_NEW_PATH]: () => import("../projects/plans/ProjectsPlansNewPage.svelte"),
  [PROJECTS_PLANS_SHOW_PATH]: () => import("../projects/plans/ProjectsPlansShowPage.svelte"),
  [PROJECTS_PLANS_FILES_SHOW_PATH]: () => import("../projects/plans/files/ProjectsPlansFilesShowPage.svelte"),
  [PROJECTS_PLANS_REVIEWS_SHOW_PATH]: () => import("../projects/plans/reviews/ProjectsPlansReviewsShowPage.svelte"),
  [PROJECTS_ARTIFACTS_INDEX_PATH]: () => import("../projects/artifacts/ProjectsArtifactsIndexPage.svelte"),
  [PROJECTS_ARTIFACTS_SHOW_PATH]: () => import("../projects/artifacts/ProjectsArtifactsShowPage.svelte"),
  [POSTS_INDEX_PATH]: () => import("../posts/PostsIndexPage.svelte"),
  [POSTS_NEW_PATH]: () => import("../posts/PostsNewPage.svelte"),
  [POSTS_SHOW_PATH]: () => import("../posts/PostsShowPage.svelte"),
  [POSTS_EDIT_PATH]: () => import("../posts/PostsEditPage.svelte"),
  [FILES_INDEX_PATH]: () => import("../files/FilesIndexPage.svelte"),
  [FILES_NEW_PATH]: () => import("../files/FilesNewPage.svelte"),
  [FILES_SHOW_PATH]: () => import("../files/FilesShowPage.svelte"),
  [FILES_EDIT_PATH]: () => import("../files/FilesEditPage.svelte"),
  [PROFILE_EDIT_PATH]: () => import("../profile/ProfileEditPage.svelte"),
  [SETTINGS_INDEX_PATH]: () => import("../settings/SettingsIndexPage.svelte"),
  [SETTINGS_PROJECTS_EDIT_PATH]: () => import("../settings/projects/SettingsProjectsEditPage.svelte"),
  [SETTINGS_PRESETS_EDIT_PATH]: () => import("../settings/presets/SettingsPresetsEditPage.svelte"),
  [SETTINGS_QUICK_AGENT_EDIT_PATH]: () => import("../settings/quick-agent/SettingsQuickAgentEditPage.svelte"),
  [SUPPORT_INDEX_PATH]: () => import("../support/SupportIndexPage.svelte"),
  [FORUM_INDEX_PATH]: () => import("../forum/ForumIndexPage.svelte"),
};

// The server setting each app's pages require, by the path they are
// under: when it is false, the nav shows no tab for them and the router
// redirects their paths to Home.
/** @type {Record<string, string>} */
export const APP_PAGES_REQUIRED_SETTINGS = {
  [SUPPORT_INDEX_PATH]: "support",
  [FORUM_INDEX_PATH]: "forum",
};

// The app's pages a person reaches from an email or a browser, such as a
// link to confirm something, which the setup guide never opens before:
// the router asks about it on the next page instead, see
// docs/design/setup-guide.md. The template's own are in router.js.
/** @type {string[]} */
export const APP_PAGES_SETUP_GUIDE_PASSED = [];

/**
 * Where a person lands once signed in, signed up, or started as a guest:
 * Home. An app may send them elsewhere, for everyone or person by person.
 * @returns {string}
 */
export function pageAfterSignInUrl() {
  return homeUrl();
}
