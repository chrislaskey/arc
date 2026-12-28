// Every page's address, so pages link to each other through here and never
// spell out a path themselves. The paths are the router's too (router.js),
// so they are named once, here. A page takes what it shows from its path,
// the way a web server would read it, so a page is a plain link, from
// another page or from a bookmark.

// The public website's home page on the web (src/public); the app has no
// page there, so its router sends `/` to the app's home.
export const PUBLIC_HOME_PATH = "/";
export const HOME_PATH = "/home";
export const ACCOUNTS_INDEX_PATH = "/accounts";
export const ACCOUNTS_SIGN_IN_PATH = "/accounts/sign-in";
export const ACCOUNTS_TRIAL_PATH = "/accounts/trial";
export const ACCOUNTS_CURRENT_SHOW_PATH = "/accounts/current";
export const ACCOUNTS_CURRENT_PASSWORD_EDIT_PATH = "/accounts/current/password/edit";
export const ACCOUNTS_CURRENT_IDENTITIES_INDEX_PATH = "/accounts/current/identities";
export const ACCOUNTS_DELETIONS_NEW_PATH = "/accounts/deletions/new";
export const ACCOUNTS_UNSUBSCRIBES_NEW_PATH = "/accounts/unsubscribes/new";
export const ACCOUNTS_PRODUCTS_INDEX_PATH = "/accounts/products";
export const ACCOUNTS_PRODUCTS_SHOW_PATH = "/accounts/products/:id";
export const ACCOUNTS_CHECKOUTS_SHOW_PATH = "/accounts/checkouts/:id";
export const ACCOUNTS_BACK_TO_APP_PATH = "/accounts/back-to-app";
export const ACCOUNTS_PURCHASES_INDEX_PATH = "/accounts/purchases";
export const ACCOUNTS_PURCHASES_SHOW_PATH = "/accounts/purchases/:id";
export const ACCOUNTS_SUBSCRIPTIONS_INDEX_PATH = "/accounts/subscriptions";
export const ACCOUNTS_SUBSCRIPTIONS_SHOW_PATH = "/accounts/subscriptions/:id";
// Arc's projects: Home lists them, and a project's pages are under
// /projects/:id, see docs/suggestions/arc-projects-and-review.md.
export const PROJECTS_NEW_PATH = "/projects/new";
export const PROJECTS_SHOW_PATH = "/projects/:id";
export const PROJECTS_AGENTS_INDEX_PATH = "/projects/:id/agents";
export const PROJECTS_AGENTS_NEW_PATH = "/projects/:id/agents/new";
export const PROJECTS_AGENTS_SHOW_PATH = "/projects/:id/agents/:agent_id";
export const PROJECTS_CODE_SHOW_PATH = "/projects/:id/code";
export const PROJECTS_CODE_REVIEWS_SHOW_PATH = "/projects/:id/code/reviews/:review_id";
export const PROJECTS_PLANS_INDEX_PATH = "/projects/:id/plans";
export const PROJECTS_PLANS_NEW_PATH = "/projects/:id/plans/new";
export const PROJECTS_PLANS_SHOW_PATH = "/projects/:id/plans/:plan";
export const PROJECTS_PLANS_FILES_SHOW_PATH = "/projects/:id/plans/:plan/files/*path";
export const PROJECTS_PLANS_REVIEWS_SHOW_PATH = "/projects/:id/plans/:plan/reviews/:review_id";
export const PROJECTS_ARTIFACTS_INDEX_PATH = "/projects/:id/artifacts";
// An artifact's path from the directory, folders and all, is its id.
export const PROJECTS_ARTIFACTS_SHOW_PATH = "/projects/:id/artifacts/*path";
// Where New project finds repositories, in the community's settings.
export const SETTINGS_PROJECTS_EDIT_PATH = "/settings/projects/edit";
export const SETTINGS_PRESETS_EDIT_PATH = "/settings/presets/edit";
// The Quick Agent's settings, in the Mac app, whose window it is.
export const SETTINGS_QUICK_AGENT_EDIT_PATH = "/settings/quick-agent/edit";
export const POSTS_INDEX_PATH = "/posts";
export const POSTS_NEW_PATH = "/posts/new";
export const POSTS_SHOW_PATH = "/posts/:id";
export const POSTS_EDIT_PATH = "/posts/:id/edit";
export const FILES_INDEX_PATH = "/files";
export const FILES_NEW_PATH = "/files/new";
export const FILES_SHOW_PATH = "/files/:id";
export const FILES_EDIT_PATH = "/files/:id/edit";
export const COMMUNITIES_INDEX_PATH = "/communities";
export const COMMUNITIES_NEW_PATH = "/communities/new";
export const COMMUNITIES_SHOW_PATH = "/communities/:id";
export const COMMUNITIES_EDIT_PATH = "/communities/:id/edit";
export const COMMUNITIES_FEED_SHOW_PATH = "/communities/:id/feed";
export const CONFLICTS_INDEX_PATH = "/conflicts";
export const INVITES_SHOW_PATH = "/invites/:code";
export const PROFILE_EDIT_PATH = "/profile/edit";
export const SETTINGS_INDEX_PATH = "/settings";
// The setup guide, see docs/design/setup-guide.md: open to anyone, since
// it may run before anyone is signed in.
export const SETUP_INDEX_PATH = "/setup";
export const SETUP_SHOW_PATH = "/setup/:step";
export const USERS_CURRENT_FEED_SHOW_PATH = "/users/current/feed";
// The other apps, each under its own path, see docs/design/multi-app.md.
export const SUPPORT_INDEX_PATH = "/support";
export const FORUM_INDEX_PATH = "/forum";
// The ops app is an entry of its own (ops.html), so a link to it loads
// the page in full: it is never one of this router's paths.
export const OPS_HOME_PATH = "/ops";

/** The pages anyone sees; every other page needs someone signed in. */
export const OPEN_PATHS = [
  HOME_PATH,
  SETTINGS_INDEX_PATH,
  ACCOUNTS_INDEX_PATH,
  ACCOUNTS_SIGN_IN_PATH,
  ACCOUNTS_TRIAL_PATH,
  ACCOUNTS_BACK_TO_APP_PATH,
  ACCOUNTS_UNSUBSCRIBES_NEW_PATH,
];

export function homeUrl() {
  return HOME_PATH;
}

/** "Try it now", on the web only: the app for a day with no sign-up. */
export function accountsTrialUrl() {
  return ACCOUNTS_TRIAL_PATH;
}

/** The accounts on this device, inside the app only. */
export function accountsIndexUrl() {
  return ACCOUNTS_INDEX_PATH;
}

// The account pages carry two things in their query, which every link
// between them keeps unless the caller says otherwise: a device's
// challenge, when it opened the page in the browser to sign in, where
// to return the code to, the desktop app's port or the iPhone app's
// scheme, and the email to fill in. So the nav's Sign in, and the pages'
// own links, all stay a device's sign-in.

/**
 * @param {string} [email] to fill in, for an account signed out on this device, else the current address's
 * @param {string} [challenge] a device's, else the current address's
 */
export function accountsSignInUrl(email = currentQuery("email"), challenge = currentQuery("challenge")) {
  return withQuery(ACCOUNTS_SIGN_IN_PATH, { email, challenge, ...appReturnQuery() });
}

/**
 * A sign-in with Apple, Google or GitHub: the server's route that sends
 * the browser to the provider. It keeps the current address's device
 * query, so the provider's sign-in ends in the device's code as a code's
 * does; `connect` attaches the provider to the signed-in account instead.
 * A full page load, not the router's: link to it with `target="_self"`.
 * See docs/design/accounts-sign-in-providers.md.
 * @param {string} provider `apple`, `google` or `github`
 * @param {{connect?: boolean}} [options]
 */
export function accountsSignInProviderUrl(provider, { connect = false } = {}) {
  return withQuery(`/api/accounts/sign-in/providers/${encodeURIComponent(provider)}`, {
    challenge: connect ? "" : currentQuery("challenge"),
    ...(connect ? {} : appReturnQuery()),
    connect: connect ? "true" : "",
  });
}

/** The iPhone app's scheme, its bundle identifier: `APP_IDENTIFIER`, which a test keeps it equal to. */
const APP_URL_SCHEME = "com.arc.app";

/**
 * Where the browser returns a device code to the app that started the
 * sign-in: the desktop app's listener on this computer, only ever a
 * loopback address, or the iPhone app's own scheme, which closes its
 * sign-in sheet. "" when neither is asked for, and the code is pasted.
 * @param {{appPort?: string, appScheme?: string}} appReturn from the page's query
 * @param {string} code
 */
export function accountsAppReturnUrl({ appPort = "", appScheme = "" }, code) {
  const query = `?code=${encodeURIComponent(code)}`;
  if (appScheme === APP_URL_SCHEME) return `${APP_URL_SCHEME}://accounts/sign-in${query}`;
  const port = Number(appPort);
  if (!/^\d+$/.test(appPort) || port < 1 || port > 65535) return "";
  return `http://127.0.0.1:${port}/${query}`;
}

/** The current address's way back to the app, for the links between the pages. */
function appReturnQuery() {
  return { app_port: currentQuery("app_port"), app_scheme: currentQuery("app_scheme") };
}

/**
 * A value in the current address's query, or "" when absent or when
 * there is no window yet.
 * @param {string} name
 */
function currentQuery(name) {
  if (typeof window === "undefined") return "";
  return new URLSearchParams(window.location.search).get(name) ?? "";
}

/**
 * @param {string} path
 * @param {Record<string, string | undefined>} values the query, without the empty ones
 */
function withQuery(path, values) {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(values)) {
    if (value) query.set(name, value);
  }
  const string = query.toString();
  return string ? `${path}?${string}` : path;
}

/**
 * The setup guide, which opens its first step to show. `from` is the
 * moment it was opened at, "settings_page" for every step and a Close;
 * `returnTo` is where it goes when it ends, Home when absent.
 * @typedef {{from?: "app_opened" | "signed_in" | "settings_page", returnTo?: string}} SetupQuery
 * @param {SetupQuery} [query]
 */
export function setupIndexUrl({ from, returnTo } = {}) {
  return withQuery(SETUP_INDEX_PATH, { from, return_to: returnTo });
}

/**
 * One step of the setup guide.
 * @param {string} step its key
 * @param {SetupQuery} [query]
 */
export function setupShowUrl(step, { from, returnTo } = {}) {
  return withQuery(SETUP_SHOW_PATH.replace(":step", encodeURIComponent(step)), { from, return_to: returnTo });
}

/** Whether a path is one of the setup guide's pages. @param {string} pathname */
export function isSetupPath(pathname) {
  return pathname === SETUP_INDEX_PATH || pathname.startsWith(`${SETUP_INDEX_PATH}/`);
}

export function postsIndexUrl() {
  return POSTS_INDEX_PATH;
}

export function projectsNewUrl() {
  return PROJECTS_NEW_PATH;
}

/** The project's overview. @param {string} id */
export function projectsShowUrl(id) {
  return PROJECTS_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** The project's agents. @param {string} id */
export function projectsAgentsIndexUrl(id) {
  return PROJECTS_AGENTS_INDEX_PATH.replace(":id", encodeURIComponent(id));
}

/** New agent, in the project's worktree. @param {string} id */
export function projectsAgentsNewUrl(id) {
  return PROJECTS_AGENTS_NEW_PATH.replace(":id", encodeURIComponent(id));
}

/**
 * An agent's page, in its project.
 * @param {string} id the project's
 * @param {string} agentId
 */
export function projectsAgentsShowUrl(id, agentId) {
  return PROJECTS_AGENTS_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace(":agent_id", encodeURIComponent(agentId));
}

/**
 * The project's code: its diff, scrolled to a review comment when one is
 * given.
 * @param {string} id
 * @param {{comment?: string}} [options]
 */
export function projectsCodeShowUrl(id, { comment = "" } = {}) {
  return withQuery(PROJECTS_CODE_SHOW_PATH.replace(":id", encodeURIComponent(id)), { comment });
}

/**
 * A review of the project's code: its comments and its agent's answers.
 * @param {string} id
 * @param {string} reviewId
 */
export function projectsCodeReviewsShowUrl(id, reviewId) {
  return PROJECTS_CODE_REVIEWS_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace(":review_id", encodeURIComponent(reviewId));
}

/** The project's plans. @param {string} id */
export function projectsPlansIndexUrl(id) {
  return PROJECTS_PLANS_INDEX_PATH.replace(":id", encodeURIComponent(id));
}

/** New plan, written by an agent. @param {string} id */
export function projectsPlansNewUrl(id) {
  return PROJECTS_PLANS_NEW_PATH.replace(":id", encodeURIComponent(id));
}

/**
 * A plan of the project: its plan.md.
 * @param {string} id
 * @param {string} plan the plan's folder name
 */
export function projectsPlansShowUrl(id, plan) {
  return PROJECTS_PLANS_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace(":plan", encodeURIComponent(plan));
}

/**
 * A file of a plan, by its path from the plan's folder.
 * @param {string} id
 * @param {string} plan
 * @param {string} path
 */
export function projectsPlansFilesShowUrl(id, plan, path) {
  const encodedPath = path.split("/").map(encodeURIComponent).join("/");
  return PROJECTS_PLANS_FILES_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace(":plan", encodeURIComponent(plan)).replace("*path", encodedPath);
}

/**
 * A review of a plan: its comments and its agent's answers.
 * @param {string} id
 * @param {string} plan
 * @param {string} reviewId
 */
export function projectsPlansReviewsShowUrl(id, plan, reviewId) {
  return PROJECTS_PLANS_REVIEWS_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace(":plan", encodeURIComponent(plan)).replace(":review_id", encodeURIComponent(reviewId));
}

/** The project's artifacts. @param {string} id */
export function projectsArtifactsIndexUrl(id) {
  return PROJECTS_ARTIFACTS_INDEX_PATH.replace(":id", encodeURIComponent(id));
}

/**
 * One of the project's artifacts, by its path from the directory.
 * @param {string} id
 * @param {string} path
 */
export function projectsArtifactsShowUrl(id, path) {
  const encodedPath = path.split("/").map(encodeURIComponent).join("/");
  return PROJECTS_ARTIFACTS_SHOW_PATH.replace(":id", encodeURIComponent(id)).replace("*path", encodedPath);
}

export function settingsProjectsEditUrl() {
  return SETTINGS_PROJECTS_EDIT_PATH;
}

export function settingsPresetsEditUrl() {
  return SETTINGS_PRESETS_EDIT_PATH;
}

export function settingsQuickAgentEditUrl() {
  return SETTINGS_QUICK_AGENT_EDIT_PATH;
}

export function postsNewUrl() {
  return POSTS_NEW_PATH;
}

/** @param {string} id */
export function postsShowUrl(id) {
  return POSTS_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** @param {string} id */
export function postsEditUrl(id) {
  return POSTS_EDIT_PATH.replace(":id", encodeURIComponent(id));
}

export function filesIndexUrl() {
  return FILES_INDEX_PATH;
}

export function filesNewUrl() {
  return FILES_NEW_PATH;
}

/** @param {string} id */
export function filesShowUrl(id) {
  return FILES_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** @param {string} id */
export function filesEditUrl(id) {
  return FILES_EDIT_PATH.replace(":id", encodeURIComponent(id));
}

export function communitiesIndexUrl() {
  return COMMUNITIES_INDEX_PATH;
}

export function communitiesNewUrl() {
  return COMMUNITIES_NEW_PATH;
}

/** @param {string} id */
export function communitiesShowUrl(id) {
  return COMMUNITIES_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** @param {string} id */
export function communitiesEditUrl(id) {
  return COMMUNITIES_EDIT_PATH.replace(":id", encodeURIComponent(id));
}

/** The community's feed: what its members do there. @param {string} id */
export function communitiesFeedShowUrl(id) {
  return COMMUNITIES_FEED_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** The person's own feed: what others did with what they made. */
export function usersCurrentFeedShowUrl() {
  return USERS_CURRENT_FEED_SHOW_PATH;
}

/** @param {string} code an invite's, as its link carries it */
export function invitesShowUrl(code) {
  return INVITES_SHOW_PATH.replace(":code", encodeURIComponent(code));
}

export function conflictsIndexUrl() {
  return CONFLICTS_INDEX_PATH;
}

export function settingsIndexUrl() {
  return SETTINGS_INDEX_PATH;
}

export function profileEditUrl() {
  return PROFILE_EDIT_PATH;
}

/** The signed-in person's account: their email, and later their plan. */
export function accountsCurrentShowUrl() {
  return ACCOUNTS_CURRENT_SHOW_PATH;
}

/** Where the signed-in person makes or changes their password. */
export function accountsCurrentPasswordEditUrl() {
  return ACCOUNTS_CURRENT_PASSWORD_EDIT_PATH;
}

/** The signed-in person's ways to log in: Apple, Google and GitHub, connected or not. */
export function accountsCurrentIdentitiesIndexUrl() {
  return ACCOUNTS_CURRENT_IDENTITIES_INDEX_PATH;
}

/** Where the signed-in person deletes their account. */
export function accountsDeletionsNewUrl() {
  return ACCOUNTS_DELETIONS_NEW_PATH;
}

/** What is for sale: plans, then one-time products. */
export function accountsProductsIndexUrl() {
  return ACCOUNTS_PRODUCTS_INDEX_PATH;
}

/** @param {string} id */
export function accountsProductsShowUrl(id) {
  return ACCOUNTS_PRODUCTS_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/**
 * Where Stripe's page returns to after paying, see docs/design/purchasing.md, P3.
 * @param {string} id
 */
export function accountsCheckoutsShowUrl(id) {
  return ACCOUNTS_CHECKOUTS_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** The signed-in person's one-time purchases. */
export function accountsPurchasesIndexUrl() {
  return ACCOUNTS_PURCHASES_INDEX_PATH;
}

/** @param {string} id */
export function accountsPurchasesShowUrl(id) {
  return ACCOUNTS_PURCHASES_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

/** The signed-in person's plans, the current one and the ended ones. */
export function accountsSubscriptionsIndexUrl() {
  return ACCOUNTS_SUBSCRIPTIONS_INDEX_PATH;
}

/** @param {string} id */
export function accountsSubscriptionsShowUrl(id) {
  return ACCOUNTS_SUBSCRIPTIONS_SHOW_PATH.replace(":id", encodeURIComponent(id));
}

export function supportIndexUrl() {
  return SUPPORT_INDEX_PATH;
}

export function forumIndexUrl() {
  return FORUM_INDEX_PATH;
}

/** The ops app's home, on the web, for staff. */
export function opsHomeUrl() {
  return OPS_HOME_PATH;
}
