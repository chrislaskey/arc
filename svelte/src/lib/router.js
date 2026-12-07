// The router: the page at each path, swapped in place as the address
// changes, so switching pages never shows a blank window. The paths are
// routes.js's, the one module that spells them out. A page is loaded the
// first time it is visited, so each page's code stays a chunk of its own.
// Before a page that needs someone signed in, the router asks who is,
// and sends a visitor to the sign-in page instead when nobody is, or in
// the app to the accounts on the device, where sign-in is reached from;
// the app never shows the sign-in pages themselves. When it cannot tell,
// or a page's code does not load, the page says so above it rather than
// going nowhere, as an error flash message (flash_messages.svelte.js),
// and a navigation closes the flash messages shown before it. The template's own pages are
// listed here, the app's in pages.js. A page whose required setting is
// false on the server (APP_PAGES_REQUIRED_SETTINGS) redirects to Home,
// as do the communities pages on a server with a single community, but
// for a community's feed. In the app, each page loaded is kept as the
// active account's last visited page, which a switch back to that account
// opens; the device's own pages, such as the accounts page, are not kept,
// nor the setup guide's, which anyone may open. On its first page since
// the app started, the router asks whether the setup guide opens, and
// opens it first, see docs/design/setup-guide.md.
import { Navigation, createRouter } from "sv-router";
import { t } from "ttag";
import AppLayout from "./layouts/AppLayout.svelte";
import { APP_PAGES, APP_PAGES_REQUIRED_SETTINGS, APP_PAGES_SETUP_GUIDE_PASSED } from "./pages.js";
import { hasDeviceAccounts, lastVisitedPageUpdate, setupGuideGet } from "./core/index.js";
import { currentServerHasSingleCommunity, currentServerLoad } from "./current_server.svelte.js";
import { currentUserLoad } from "./current_user.svelte.js";
import { errorMessageOf } from "./error_message.js";
import { flashMessageShow, flashMessagesClear } from "./flash_messages.svelte.js";
import {
  ACCOUNTS_INDEX_PATH,
  ACCOUNTS_CURRENT_PASSWORD_EDIT_PATH,
  ACCOUNTS_CURRENT_IDENTITIES_INDEX_PATH,
  ACCOUNTS_DELETIONS_NEW_PATH,
  ACCOUNTS_UNSUBSCRIBES_NEW_PATH,
  ACCOUNTS_PRODUCTS_INDEX_PATH,
  ACCOUNTS_PRODUCTS_SHOW_PATH,
  ACCOUNTS_CHECKOUTS_SHOW_PATH,
  ACCOUNTS_BACK_TO_APP_PATH,
  ACCOUNTS_PURCHASES_INDEX_PATH,
  ACCOUNTS_PURCHASES_SHOW_PATH,
  ACCOUNTS_SUBSCRIPTIONS_INDEX_PATH,
  ACCOUNTS_SUBSCRIPTIONS_SHOW_PATH,
  ACCOUNTS_CURRENT_SHOW_PATH,
  ACCOUNTS_SIGN_IN_PATH,
  ACCOUNTS_TRIAL_PATH,
  COMMUNITIES_EDIT_PATH,
  COMMUNITIES_FEED_SHOW_PATH,
  COMMUNITIES_INDEX_PATH,
  COMMUNITIES_NEW_PATH,
  COMMUNITIES_SHOW_PATH,
  CONFLICTS_INDEX_PATH,
  USERS_CURRENT_FEED_SHOW_PATH,
  HOME_PATH,
  INVITES_SHOW_PATH,
  OPEN_PATHS,
  PUBLIC_HOME_PATH,
  SETUP_INDEX_PATH,
  SETUP_SHOW_PATH,
  accountsIndexUrl,
  accountsSignInUrl,
  homeUrl,
  isSetupPath,
  setupIndexUrl,
} from "./routes.js";

/** Whether the setup guide was asked about at `app_opened` since the app started. */
let setupGuideAsked = false;

/**
 * The pages a person reaches from an email or a browser, which the setup
 * guide never opens before; the router asks on the next page instead.
 * The app's own are in pages.js.
 */
const SETUP_GUIDE_PASSED_PATHS = [ACCOUNTS_UNSUBSCRIBES_NEW_PATH, ACCOUNTS_BACK_TO_APP_PATH, ...APP_PAGES_SETUP_GUIDE_PASSED];

/** The device's own pages, never kept as an account's last visited page. */
const DEVICE_PATHS = [ACCOUNTS_INDEX_PATH, ACCOUNTS_SIGN_IN_PATH, ACCOUNTS_TRIAL_PATH, ACCOUNTS_BACK_TO_APP_PATH];

const { navigate, route } = createRouter({
  layout: AppLayout,
  hooks: {
    async beforeLoad({ pathname, search }) {
      flashMessagesClear();
      // `/` is the public website's on the web; the app's home is its own path
      if (pathname === PUBLIC_HOME_PATH) throw navigateToUrl(homeUrl());
      // In the app a sign-in happens in the browser, from the accounts page
      const webOnly = [ACCOUNTS_SIGN_IN_PATH, ACCOUNTS_TRIAL_PATH];
      if (hasDeviceAccounts && webOnly.includes(pathname)) {
        throw navigateToUrl(accountsIndexUrl());
      }
      // Once a launch, on the first page the guide may open before
      const setupGuidePassed = isSetupPath(pathname) || SETUP_GUIDE_PASSED_PATHS.includes(pathname) || "app_scheme" in search;
      if (!setupGuideAsked && !setupGuidePassed) {
        setupGuideAsked = true;
        const query = new URLSearchParams(Object.entries(search).map(([name, value]) => [name, String(value)])).toString();
        const returnTo = query ? `${pathname}?${query}` : pathname;
        const shown = await setupGuideGet("app_opened").then(
          (guide) => guide.shown,
          (problem) => {
            const reason = errorMessageOf(problem);
            flashMessageShow(t`Could not check the setup guide: ${reason}`, { tone: "error" });
            return false;
          },
        );
        if (shown) throw navigateToUrl(setupIndexUrl({ from: "app_opened", returnTo }));
      }
      if (OPEN_PATHS.includes(pathname) || isSetupPath(pathname)) return;
      let user;
      try {
        user = await currentUserLoad();
      } catch (problem) {
        const reason = errorMessageOf(problem);
        flashMessageShow(t`Could not check who is signed in: ${reason}`, { tone: "error" });
        return;
      }
      if (!user) throw navigateToUrl(hasDeviceAccounts ? accountsIndexUrl() : accountsSignInUrl());
      const setting = settingRequiredByPath(pathname);
      if (setting && !(await settingEnabled(setting))) throw navigateToUrl(homeUrl());
      if (isCommunitiesPath(pathname)) {
        await currentServerLoad().catch(() => {});
        if (currentServerHasSingleCommunity()) throw navigateToUrl(homeUrl());
      }
    },
    afterLoad() {
      const { pathname, search } = window.location;
      if (!hasDeviceAccounts || DEVICE_PATHS.includes(pathname) || isSetupPath(pathname)) return;
      // Nobody may be active yet; the page shows either way
      lastVisitedPageUpdate(pathname + search).catch(() => {});
    },
    onError(problem) {
      // A redirect from beforeLoad arrives here too
      if (problem instanceof Navigation || problem instanceof Promise) return;
      const reason = errorMessageOf(problem);
      flashMessageShow(t`This page could not load: ${reason}`, { tone: "error" });
    },
  },
  ...APP_PAGES,
  [ACCOUNTS_INDEX_PATH]: () => import("../accounts/AccountsIndexPage.svelte"),
  [ACCOUNTS_SIGN_IN_PATH]: () => import("../accounts/AccountsSignInPage.svelte"),
  [ACCOUNTS_TRIAL_PATH]: () => import("../accounts/AccountsTrialPage.svelte"),
  [COMMUNITIES_INDEX_PATH]: () => import("../communities/CommunitiesIndexPage.svelte"),
  [COMMUNITIES_NEW_PATH]: () => import("../communities/CommunitiesNewPage.svelte"),
  [COMMUNITIES_SHOW_PATH]: () => import("../communities/CommunitiesShowPage.svelte"),
  [COMMUNITIES_EDIT_PATH]: () => import("../communities/CommunitiesEditPage.svelte"),
  [COMMUNITIES_FEED_SHOW_PATH]: () => import("../communities/feed/CommunitiesFeedShowPage.svelte"),
  [USERS_CURRENT_FEED_SHOW_PATH]: () => import("../users/current/feed/UsersCurrentFeedShowPage.svelte"),
  [INVITES_SHOW_PATH]: () => import("../invites/InvitesShowPage.svelte"),
  [CONFLICTS_INDEX_PATH]: () => import("../conflicts/ConflictsIndexPage.svelte"),
  [SETUP_INDEX_PATH]: () => import("../setup/SetupIndexPage.svelte"),
  [SETUP_SHOW_PATH]: () => import("../setup/SetupShowPage.svelte"),
  [ACCOUNTS_CURRENT_SHOW_PATH]: () => import("../accounts/current/AccountsCurrentShowPage.svelte"),
  [ACCOUNTS_CURRENT_PASSWORD_EDIT_PATH]: () => import("../accounts/current/password/AccountsCurrentPasswordEditPage.svelte"),
  [ACCOUNTS_CURRENT_IDENTITIES_INDEX_PATH]: () => import("../accounts/current/identities/AccountsCurrentIdentitiesIndexPage.svelte"),
  [ACCOUNTS_DELETIONS_NEW_PATH]: () => import("../accounts/deletions/AccountsDeletionsNewPage.svelte"),
  [ACCOUNTS_UNSUBSCRIBES_NEW_PATH]: () => import("../accounts/unsubscribes/AccountsUnsubscribesNewPage.svelte"),
  [ACCOUNTS_PRODUCTS_INDEX_PATH]: () => import("../accounts/products/AccountsProductsIndexPage.svelte"),
  [ACCOUNTS_PRODUCTS_SHOW_PATH]: () => import("../accounts/products/AccountsProductsShowPage.svelte"),
  [ACCOUNTS_CHECKOUTS_SHOW_PATH]: () => import("../accounts/checkouts/AccountsCheckoutsShowPage.svelte"),
  [ACCOUNTS_BACK_TO_APP_PATH]: () => import("../accounts/AccountsBackToAppPage.svelte"),
  [ACCOUNTS_PURCHASES_INDEX_PATH]: () => import("../accounts/purchases/AccountsPurchasesIndexPage.svelte"),
  [ACCOUNTS_PURCHASES_SHOW_PATH]: () => import("../accounts/purchases/AccountsPurchasesShowPage.svelte"),
  [ACCOUNTS_SUBSCRIPTIONS_INDEX_PATH]: () => import("../accounts/subscriptions/AccountsSubscriptionsIndexPage.svelte"),
  [ACCOUNTS_SUBSCRIPTIONS_SHOW_PATH]: () => import("../accounts/subscriptions/AccountsSubscriptionsShowPage.svelte"),
});

/**
 * The server setting the page at a path needs, if any.
 * @param {string} pathname
 * @returns {string | undefined}
 */
function settingRequiredByPath(pathname) {
  const path = Object.keys(APP_PAGES_REQUIRED_SETTINGS).find((path) => pathname === path || pathname.startsWith(`${path}/`));
  return path && APP_PAGES_REQUIRED_SETTINGS[path];
}

/**
 * Whether a setting is true on the current server; when its settings
 * cannot be read, true, and the server refuses what is disabled.
 * @param {string} setting
 */
async function settingEnabled(setting) {
  try {
    const server = await currentServerLoad();
    return /** @type {Record<string, unknown>} */ (server.settings)[setting] ?? true;
  } catch {
    return true;
  }
}

/**
 * Whether the path is one of the communities pages a server with a single
 * community has none of; a community's feed it has.
 * @param {string} pathname
 */
function isCommunitiesPath(pathname) {
  if (pathname.endsWith("/feed")) return false;
  return pathname === COMMUNITIES_INDEX_PATH || pathname.startsWith(`${COMMUNITIES_INDEX_PATH}/`);
}

/**
 * The current page's path parameters, such as `id` in `/posts/:id`.
 * @returns {Record<string, string>}
 */
export function pathParams() {
  return /** @type {Record<string, string>} */ (route.params);
}

/** The current page's path, such as `/posts/1`; reactive. */
export function currentPathname() {
  return route.pathname;
}

// The router types its paths; ours come from routes.js, so any path goes.
const navigateToPath = /** @type {(pathname: string, options?: {search?: string, replace?: boolean}) => Promise<unknown>} */ (/** @type {unknown} */ (navigate));

/**
 * Shows the page at a URL from routes.js in place of the current one, and
 * adds it to the history as a link would, or with `replace`, takes the
 * current page's place in it.
 * @param {string} url
 * @param {{replace?: boolean}} [options]
 */
export function navigateToUrl(url, { replace = false } = {}) {
  const queryStart = url.indexOf("?");
  if (queryStart === -1) return navigateToPath(url, { replace });
  return navigateToPath(url.slice(0, queryStart), { search: url.slice(queryStart), replace });
}
