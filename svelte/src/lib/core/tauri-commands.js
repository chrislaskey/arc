// app_core over the Tauri app's commands (../../../../tauri/src/).
import { addPluginListener, convertFileSrc, invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "ttag";
import { FormError } from "./form_error.js";

/** The user signed in on this device; null when nobody is. */
export function currentUserGet() {
  return invoke("current_user_get");
}

/**
 * The signed-in user's new name, written on this device and synced when it next can.
 * @param {string} name
 */
export function currentUserUpdate(name) {
  return invoke("current_user_update", { name });
}

/** The community the person works in on this device; null when they are in none. */
export function currentCommunityGet() {
  return invoke("current_community_get");
}

/** The keys of the feature flags on for the person in the community they work in. @returns {Promise<string[]>} */
export function featureFlagsCurrentList() {
  return invoke("feature_flags_current_list");
}

/** @param {string} communityId one the person is a member of */
export function currentCommunityUpdate(communityId) {
  return invoke("current_community_update", { communityId });
}

/**
 * A command, whose error, `{error, errors}`, is thrown as the browser's
 * would be: a FormError when fields were wrong, else an Error.
 * @param {string} command
 * @param {import("@tauri-apps/api/core").InvokeArgs} [args]
 * @param {import("@tauri-apps/api/core").InvokeOptions} [options]
 */
async function invoke(command, args, options) {
  try {
    return await tauriInvoke(command, args, options);
  } catch (problem) {
    throw errorOf(problem);
  }
}

/**
 * A command's `{error, errors, code, entitlement}` as an Error; anything
 * else as it is.
 * @param {unknown} problem
 */
function errorOf(problem) {
  if (problem && typeof problem === "object" && "error" in problem) {
    const { error, errors, code, entitlement } =
      /** @type {{error: string, errors?: Record<string, string[]>, code?: string, entitlement?: string}} */ (problem);
    return errors ? new FormError(error, errors) : Object.assign(new Error(error), { code, entitlement });
  }
  return problem;
}

/**
 * Where to PUT the picture the person picked, asked of the web server.
 * @param {string} contentType
 * @param {number} size in bytes
 * @returns {Promise<{upload_url: string, content_type: string, key: string}>}
 */
export function avatarsUploadsCreate(contentType, size) {
  return invoke("avatars_uploads_create", { contentType, size });
}

/**
 * Makes the uploaded file the user's picture, on the web server, and
 * here at once; answers the user.
 * @param {string} key
 */
export function avatarsUpdate(key) {
  return invoke("avatars_update", { key });
}

// The app asks for no password at a sign-in: it happens in the system
// browser, on the web's sign-in page, which ends by showing a code the
// person pastes into the app, see accountsSignInStart.

/** @param {string} _email */
export function accountsSignIn(_email) {
  return Promise.reject(new Error("in the app, sign in from the accounts page"));
}

/** @param {string} _pending @param {string} _code */
export function accountsCode(_pending, _code) {
  return Promise.reject(new Error("in the app, sign in from the accounts page"));
}

/** @param {string} _pending @param {string} [_challenge] */
export function accountsSignInConfirm(_pending, _challenge) {
  return Promise.reject(new Error("in the app, sign in from the accounts page"));
}

/** @param {string} _email @param {string} _password @param {string} [_challenge] */
export function accountsSignInPassword(_email, _password, _challenge) {
  return Promise.reject(new Error("in the app, sign in from the accounts page"));
}

/**
 * @typedef {{id: string, user_id: string, provider: string, subject: string, email: string, inserted_at: string, updated_at: string, last_signed_in_at: string}} Identity
 */

/**
 * The signed-in person's ways to log in with Apple, Google and GitHub,
 * asked of the server, so only when online.
 * @returns {Promise<Identity[]>}
 */
export function accountsIdentitiesList() {
  return invoke("accounts_identities_list");
}

/**
 * Connecting a provider needs the browser signed in, so the app leaves
 * it to the website.
 * @param {string} _provider
 * @returns {Promise<void>}
 */
export function accountsIdentitiesConnect(_provider) {
  return Promise.reject(new Error(t`Connect a new way to log in on the website. It then works in the app too.`));
}

/**
 * Disconnects one of the signed-in person's ways to log in, on the
 * server, so only when online.
 * @param {string} id
 * @returns {Promise<Identity>}
 */
export function accountsIdentitiesDelete(id) {
  return invoke("accounts_identities_delete", { id });
}

/**
 * Whether the signed-in person has a password, asked of the server, so
 * only when online.
 * @returns {Promise<{is_set: boolean}>}
 */
export function accountsPasswordGet() {
  return invoke("accounts_password_get");
}

/**
 * The signed-in person's password, kept by the server, so only when online.
 * @param {string} password
 */
export function accountsPasswordUpdate(password) {
  return invoke("accounts_password_update", { password });
}

/**
 * The signed-in person's preferences, kept on this device and synced:
 * `locale`, the language chosen, and `theme`, the theme chosen,
 * each null to follow the device.
 * @returns {Promise<{locale: string | null, theme: string | null, notifications_email: string | null, notifications_push: string | null}>}
 */
export function accountsPreferencesGet() {
  return invoke("accounts_preferences_get");
}

/**
 * One of the signed-in person's preferences, null for its default,
 * written on this device and synced when it next can, then all of them.
 * @param {"locale" | "theme" | "notifications_email" | "notifications_push"} key
 * @param {unknown} value
 * @returns {Promise<{locale: string | null, theme: string | null, notifications_email: string | null, notifications_push: string | null}>}
 */
export function accountsPreferencesUpdate(key, value) {
  return invoke("accounts_preferences_update", { key, value });
}

/**
 * Whether this device can be notified when the app is closed: an iPhone
 * (../../../../tauri/src/accounts/push_tokens.rs).
 * @returns {Promise<boolean>}
 */
export function accountsPushTokensAvailable() {
  return invoke("accounts_push_tokens_available");
}

/** Asks the person's permission, the first time, then gives the server this phone's push token. */
export function accountsPushTokensUpdate() {
  return invoke("accounts_push_tokens_update");
}

/**
 * Opens the system's notification settings for this app: this app's page
 * in an iPhone's Settings, or the Notifications pane of a Mac's System
 * Settings (../../../../tauri/src/notifications_settings.rs).
 */
export function notificationsSettingsOpen() {
  return invoke("notifications_settings_open");
}

/**
 * Calls back with the page a tapped notification opens, also when the
 * tap launched the app; nothing on a device that is not pushed to.
 * @param {(path: string) => unknown} callback
 */
export async function onPushTapped(callback) {
  if (!(await accountsPushTokensAvailable())) return;
  await addPluginListener("notifications", "notificationClicked", (/** @type {any} */ tapped) => {
    const path = tapped?.data?.path;
    if (typeof path === "string" && path.startsWith("/")) callback(path);
  });
  await tauriInvoke("plugin:notifications|set_click_listener_active", { active: true });
}

/** @param {string} _pending */
export function accountsCodeResend(_pending) {
  return Promise.reject(new Error("in the app, sign in from the accounts page"));
}

/**
 * Opens the browser on the web's sign-in page, with the email filled in
 * for an account signed out on this device, and waits for its code;
 * on an iPhone the page opens in the sign-in sheet over the app,
 * answered `{in_sheet: true}`, which returns the code itself.
 * @param {string} [email]
 * @param {string} [serverId] the server to sign in to, the default one when none
 * @returns {Promise<{in_sheet: boolean}>}
 */
export function accountsSignInStart(email, serverId) {
  return invoke("accounts_sign_in_start", { email: email || null, serverId: serverId || null });
}

/** The sign-in waiting on the browser, `{email, started_at}`, or null. */
export function accountsSignInPending() {
  return invoke("accounts_sign_in_pending");
}

/**
 * Exchanges the code the browser showed for the session, which becomes
 * the active account: `{outcome: "signed_in", user}`. On a device with a
 * local user, and an account new to it, nothing is done yet and it
 * answers `{outcome: "pending_move", email, items}`: the person chooses
 * localUsersMove or localUsersKeepSeparate.
 * @param {string} code
 * @returns {Promise<{outcome: "signed_in", user: object} | {outcome: "pending_move", email: string, items: number}>}
 */
export function accountsSignInFinish(code) {
  return invoke("accounts_sign_in_finish", { code });
}

export function accountsSignInCancel() {
  return invoke("accounts_sign_in_cancel");
}

/**
 * Calls back when the code came back to the app by itself, from the
 * desktop's browser or the iPhone's sign-in sheet, and the sign-in
 * finished: `{result: "finished", finished}`, with what
 * accountsSignInFinish answers, or `{result: "failed", error}`; or
 * `{result: "cancelled"}` when the person closed the iPhone's sheet.
 * Failed and cancelled end the sheet's sign-in.
 * @param {(returned: {result: "finished", finished: any} | {result: "failed", error: string} | {result: "cancelled"}) => void} callback
 * @returns {() => void} stops listening
 */
export function onAccountsSignInReturned(callback) {
  const stopping = listen("accounts-sign-in-returned", (event) => callback(/** @type {any} */ (event.payload)));
  return () => {
    stopping.then((stop) => stop());
  };
}

/**
 * Syncs what waits first, then signs out and closes the account, whose
 * data stays on the device for the next sign-in.
 */
export function accountsSignOut() {
  return invoke("accounts_sign_out");
}

/** The app keeps the accounts signed in on this device, see deviceAccountsList. */
export const hasDeviceAccounts = true;

export function deviceAccountsList() {
  return invoke("device_accounts_list");
}

/**
 * Makes a signed-in account the active one, which then syncs. Answers
 * `{user, last_visited_page}`, the page they were last on in that
 * account, or null for none.
 * @param {string} id the account's id on this device
 */
export function deviceAccountsSwitch(id) {
  return invoke("device_accounts_switch", { id });
}

/**
 * Switches to the next signed-in account, in the order they were added to
 * this device, which then syncs. Answers `{user, last_visited_page}`, as
 * deviceAccountsSwitch, or null when no other account is signed in.
 */
export function deviceAccountsSwitchNext() {
  return invoke("device_accounts_switch_next");
}

/** The active account's last visited page, such as `/posts?page=2`, or null for none. */
export function lastVisitedPageGet() {
  return invoke("last_visited_page_get");
}

/**
 * Keeps the page as the active account's last visited page.
 * @param {string} path the path with its query, such as `/posts?page=2`
 */
export function lastVisitedPageUpdate(path) {
  return invoke("last_visited_page_update", { path });
}

/** Closes the active account, which stays signed in, before adding another. */
export function deviceAccountsDeactivate() {
  return invoke("device_accounts_deactivate");
}

/**
 * Removes an account and its data from this device. Answers
 * `{outcome: "removed"}`, or, when a change would be lost and the person
 * has not chosen to lose it, `{outcome: "changes_would_be_lost", pending,
 * conflicts}` with nothing done.
 * @param {string} id the account's id on this device
 * @param {boolean} losingChanges
 */
export function deviceAccountsRemove(id, losingChanges) {
  return invoke("device_accounts_remove", { id, losingChanges });
}

/**
 * The server the pages are on: the active account's, else the app's own.
 * `default` is whether it is the app's own, the only one that sells;
 * `settings` what it offers, as the device last fetched them.
 * @returns {Promise<{display_name: string, host: string, default: boolean, settings: {accounts_sign_up: boolean, accounts_sign_in_code: boolean, accounts_sign_in_apple: boolean, accounts_sign_in_google: boolean, accounts_sign_in_github: boolean, accounts_purchasing: boolean, support: boolean, forum: boolean, communities: "multiple" | "single", feature_flags: Record<string, {user_ids: string[], community_ids: string[], percent: number, everyone: boolean}>}}>}
 */
export function serversCurrentGet() {
  return invoke("servers_current_get");
}

/**
 * Calls back when the current server's settings changed, fetched after a
 * sync whose answers carried another version.
 * @param {() => void} callback
 * @returns {() => void} stops listening
 */
export function onServersCurrentChanged(callback) {
  const stopping = listen("servers-current-changed", () => callback());
  return () => {
    stopping.then((stop) => stop());
  };
}

/**
 * Which servers other than the build's default the app may sign in to:
 * "none", "listed_only" or "any".
 * @returns {Promise<"none" | "listed_only" | "any">}
 */
export function multiServerGet() {
  return invoke("multi_server_get");
}

/**
 * Keeps a server checked with serversGet, checked again, for a sign-in
 * to start there: `{id, url}`.
 * @param {string} url
 */
export function deviceServersCreate(url) {
  return invoke("device_servers_create", { url });
}

/**
 * Checks a server other than the build's default, before signing in
 * there: `{url, name, display_name, listing}`, the URL as its origin and
 * `listing` one of "default", "listed", "unlisted" or "unchecked"; refused
 * for a server of another app or protocol version.
 * @param {string} url
 */
export function serversGet(url) {
  return invoke("servers_get", { url });
}

// Trial users are the web's; a device has a local user instead.

export function accountsTrialGet() {
  return Promise.resolve(false);
}

export function accountsTrialCreate() {
  return Promise.reject(new Error("only the web has trials"));
}

// Purchasing is the web server's: these commands ask its API as the
// signed-in person (../../../../tauri/src/purchasing.rs). Stripe's pages open
// in the system browser, so a checkout and the portal answer no `url`.

export function accountsProductsList() {
  return invoke("accounts_products_list");
}

/** @param {string} id */
export function accountsProductsGet(id) {
  return invoke("accounts_products_get", { id });
}

/** @param {string} priceId */
export function accountsCheckoutsCreate(priceId) {
  return invoke("accounts_checkouts_create", { priceId });
}

/** @param {string} id */
export function accountsCheckoutsGet(id) {
  return invoke("accounts_checkouts_get", { id });
}

export function accountsPurchasesList() {
  return invoke("accounts_purchases_list");
}

/** @param {string} id */
export function accountsPurchasesGet(id) {
  return invoke("accounts_purchases_get", { id });
}

export function accountsSubscriptionsList() {
  return invoke("accounts_subscriptions_list");
}

/** @param {string} id */
export function accountsSubscriptionsGet(id) {
  return invoke("accounts_subscriptions_get", { id });
}

/**
 * @param {string} id
 * @param {object} change
 */
export function accountsSubscriptionsUpdate(id, change) {
  return invoke("accounts_subscriptions_update", { id, change });
}

/** @param {string} id */
export function accountsSubscriptionsPortalCreate(id) {
  return invoke("accounts_subscriptions_portal_create", { id });
}

// A local user: someone using the app on this device without signing
// up, see docs/design/accounts-local-and-trial-users.md.

/**
 * Whether the accounts page offers Skip.
 * @returns {Promise<boolean>}
 */
export function localUsersCanCreate() {
  return invoke("local_users_can_create");
}

/** Skip: makes the device's local user and opens the app as them. */
export function localUsersCreate() {
  return invoke("local_users_create");
}

/** Moves what the local user made into the account of the pending move. */
export function localUsersMove() {
  return invoke("local_users_move");
}

/** Adds the account of the pending move beside the local user. */
export function localUsersKeepSeparate() {
  return invoke("local_users_keep_separate");
}

/**
 * The repositories New project offers, found in the directories the
 * community's settings list (`projects_repository_directories`), and
 * each listed directory as found on disk, see
 * core/src/app/repositories.rs.
 * @param {string} communityId
 * @returns {Promise<{directories: {path: string, full_path: boolean, exists: boolean, repository_count: number}[], repositories: {path: string, label: string, artifacts_directory: string}[]}>}
 */
export function repositoriesList(communityId) {
  return invoke("repositories_list", { communityId });
}

/**
 * @typedef {{id: string, community_id: string, user_id: string, name: string, repository_path: string, branch: string, base_branch: string, worktree_path: string, artifacts_directory: string, status: "active" | "merged" | "closed", inserted_at: string, updated_at: string, version: number}} Project
 * @typedef {{community_id: string, name: string, repository_path: string, branch: string, base_branch: string, artifacts_directory: string}} ProjectNew
 */

// Projects are online: each call asks the server at once.

/**
 * The community's projects, newest first.
 * @param {string} communityId
 * @returns {Promise<Project[]>}
 */
export function projectsList(communityId) {
  return invoke("projects_list", { communityId });
}

/**
 * @param {string} id
 * @returns {Promise<Project>}
 */
export function projectsGet(id) {
  return invoke("projects_get", { id });
}

/**
 * @typedef {{kind: "context" | "added" | "removed", old_number: number | null, new_number: number | null, text: string}} DiffLine
 * @typedef {{path: string, previous_path: string | null, status: "added" | "modified" | "removed" | "renamed", is_binary: boolean, added_line_count: number, removed_line_count: number, lines: DiffLine[], omitted_line_count: number, html_hunks: string[]}} FileChange
 * @typedef {"conflicted" | "unstaged" | "untracked" | "staged"} GitChange
 * @typedef {{repository_name: string | null, branch: string | null, commit: string | null, upstream: string | null, ahead: number, behind: number, staged: number, unstaged: number, untracked: number, conflicted: number, dirty: boolean, most_important_change: GitChange | null}} GitStatus
 * @typedef {{base_branch: string, base_commit: string, files: FileChange[], git: GitStatus | null}} CodeChanges
 * @typedef {{message: string}} CommitNew
 * @typedef {{commit: string}} CommitCreated
 * @typedef {{outcome: "rebased" | "already_up_to_date"}} RebaseCreated
 */

// A project's code changes are read on the server's disk, see
// core/src/app/code_changes.rs.

/**
 * What the project's worktree changed against its base branch, file by
 * file: each change with the lines around it, or its whole function.
 * @param {string} projectId
 * @returns {Promise<CodeChanges>}
 */
export function codeChangesList(projectId) {
  return invoke("code_changes_list", { projectId });
}

/**
 * One of the project's changed files with every line of it, not only
 * its changes.
 * @param {string} projectId
 * @param {string} path
 * @returns {Promise<FileChange>}
 */
export function codeChangesGet(projectId, path) {
  return invoke("code_changes_get", { projectId, path });
}

/**
 * @typedef {"heading" | "group" | "item" | "quote" | "paragraph" | "code" | "table" | "rule"} PlanLineKind
 * @typedef {{number: number, kind: PlanLineKind, level: number, indent: number, marker: string | null, open: boolean, text: string, html: string, link: string | null}} PlanLine
 * @typedef {{path: string, title: string | null, lines: PlanLine[], modified_at: string}} PlanFile
 * @typedef {{slug: string, title: string, open_count: number, modified_at: string}} PlanSummary
 * @typedef {{directory: string, plans: PlanSummary[]}} PlansList
 * @typedef {{html: string, lines: PlanLine[]}} PlanOpenSection
 * @typedef {{slug: string, title: string, directory: string, file: PlanFile, open: PlanOpenSection[]}} Plan
 */

// A project's plans: folders of Markdown in its artifacts directory, read
// on the server's disk as lines, see core/src/app/plans.rs and
// core/src/app/plans_files.rs. A link in a line's HTML to a file of the
// plan reads `#plan-file:<path>`, and to another artifact
// `#plan-artifact:<path>`.

/**
 * The project's plans, the last changed first.
 * @param {string} projectId
 * @returns {Promise<PlansList>}
 */
export function plansList(projectId) {
  return invoke("plans_list", { projectId });
}

/**
 * A plan: its plan.md as lines, and its open lines by section.
 * @param {string} projectId
 * @param {string} plan
 * @returns {Promise<Plan>}
 */
export function plansGet(projectId, plan) {
  return invoke("plans_get", { projectId, plan });
}

/**
 * @typedef {{name: string, prompt: string, agent: "claude" | "codex", terminal: "tmux" | "rex"}} PlanNew
 * @typedef {{slug: string, agent: Agent}} PlanCreated
 */

/**
 * A new plan: its folder, from its name, with plan.md and its first
 * sections, and its agent started on the server with the prompt.
 * @param {string} projectId
 * @param {PlanNew} plan
 * @returns {Promise<PlanCreated>}
 */
export function plansCreate(projectId, plan) {
  return invoke("plans_create", { projectId, plan });
}

/**
 * Open in vim: opens a file of the plan in vim, in a new Rex window on
 * the server's machine.
 * @param {string} projectId
 * @param {string} plan
 * @param {string} path from the plan's folder
 * @returns {Promise<{path: string}>}
 */
export function plansEditorWindowsCreate(projectId, plan, path) {
  return invoke("plans_editor_windows_create", { projectId, plan, path });
}

/**
 * A file of a plan, as lines, by its path from the plan's folder.
 * @param {string} projectId
 * @param {string} plan
 * @param {string} path
 * @returns {Promise<PlanFile>}
 */
export function plansFilesGet(projectId, plan, path) {
  return invoke("plans_files_get", { projectId, plan, path });
}

/**
 * @typedef {"image" | "html" | "markdown" | "text" | "pdf" | "video" | "audio" | "other"} ArtifactKind
 * @typedef {{path: string, size: number, modified_at: string, kind: ArtifactKind}} ArtifactFile
 * @typedef {{directory: string, files: ArtifactFile[], truncated: boolean}} ArtifactsList
 * @typedef {{type: "linked"} | {type: "text", text: string} | {type: "markdown", html: string} | {type: "too_large"} | {type: "not_text"}} ArtifactContent
 * @typedef {{file: ArtifactFile, content: ArtifactContent}} Artifact
 * @typedef {{url: string, expires_at: string}} ArtifactsLink
 */

// A project's artifacts are read on the server's disk, and its files
// served at a link's address, see core/src/app/artifacts.rs and
// core/src/app/artifacts_links.rs.

/**
 * The files in the project's artifacts directory, newest first.
 * @param {string} projectId
 * @returns {Promise<ArtifactsList>}
 */
export function artifactsList(projectId) {
  return invoke("artifacts_list", { projectId });
}

/**
 * One artifact, by its path from the directory, with its text, or its
 * Markdown as HTML.
 * @param {string} projectId
 * @param {string} path
 * @returns {Promise<Artifact>}
 */
export function artifactsGet(projectId, path) {
  return invoke("artifacts_get", { projectId, path });
}

/**
 * A link that opens the project's artifacts for some hours: a file's
 * address is its `url`, then the file's path.
 * @param {string} projectId
 * @returns {Promise<ArtifactsLink>}
 */
export function artifactsLinksCreate(projectId) {
  return invoke("artifacts_links_create", { projectId });
}

/**
 * Opens an artifact's address in the system browser.
 * @param {string} url
 * @returns {Promise<void>}
 */
export function artifactsLinksOpen(url) {
  return invoke("artifacts_links_open", { url });
}

/**
 * @typedef {{id: string, project_id: string, user_id: string, number: number, note: string, plan: string | null, agent_id: string | null, submitted_at: string | null, inserted_at: string, updated_at: string, version: number}} Review
 * @typedef {{id: string, review_id: string, project_id: string, user_id: string, path: string, line: number, end_line: number, line_text: string, commit_sha: string, body: string, resolved_at: string | null, inserted_at: string, updated_at: string, version: number}} ReviewComment
 * @typedef {{comment_id: string, state: "same" | "moved" | "changed" | "removed", line: number, end_line: number, line_text: string}} ReviewCommentPlace
 * @typedef {{review: Review, comments: ReviewComment[], places: ReviewCommentPlace[]}} ReviewWithComments
 * @typedef {{plan?: string | null, path: string, line: number, end_line?: number | null, body: string}} ReviewCommentNew
 */

// Reviews are comments on a project's lines, sent together to an agent,
// see core/src/app/reviews.rs.

/**
 * The project's reviews, newest first, each with its comments: every
 * submitted one, and the person's own draft.
 * @param {string} projectId
 * @returns {Promise<ReviewWithComments[]>}
 */
export function reviewsList(projectId) {
  return invoke("reviews_list", { projectId });
}

/**
 * The reviews of the project's plan, newest first, each with its
 * comments, as `reviewsList`.
 * @param {string} projectId
 * @param {string} plan the plan's folder name
 * @returns {Promise<ReviewWithComments[]>}
 */
export function reviewsListInPlan(projectId, plan) {
  return invoke("reviews_list_in_plan", { projectId, plan });
}

/**
 * One review, with its comments.
 * @param {string} id
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsGet(id) {
  return invoke("reviews_get", { id });
}

/**
 * Sends the draft review to a new agent of the project, which answers
 * each comment. It starts a terminal: made on the server's machine.
 * @param {string} id
 * @param {string} note about the whole review, may be blank
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsSubmit(id, note) {
  return invoke("reviews_submit", { id, submit: { note } });
}

/**
 * Closes the sent review: resolves each of its comments and stops its
 * agent. It stops a terminal: the server takes it from the apps alone, by
 * their bearer token, so a browser's page is refused.
 * @param {string} id
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsClose(id) {
  return invoke("reviews_close", { id });
}

/**
 * A new comment on a line of the project's code, in the person's draft
 * review, made with their first comment; with `plan`, on a line of a
 * file of that plan, in their draft review of the plan.
 * @param {string} projectId
 * @param {ReviewCommentNew} comment
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsCreate(projectId, comment) {
  return invoke("reviews_comments_create", { projectId, comment });
}

/**
 * @typedef {{from_agent: boolean, text: string, html: string | null, at: string | null}} ReviewAnswerMessage
 * @typedef {{comment_id: string, messages: ReviewAnswerMessage[], answering: boolean}} ReviewCommentAnswers
 * @typedef {{review_id: string, agent_id: string, comments: ReviewCommentAnswers[], general: ReviewAnswerMessage[], general_answering: boolean}} ReviewAnswers
 * @typedef {{id: string, review_id: string, comment_id: string | null, body: string, prompt: string}} ReviewMessage
 */

/**
 * What the agents of the project's sent reviews answered, read from
 * their transcripts: the reviews with a comment not yet resolved.
 * @param {string} projectId
 * @returns {Promise<ReviewAnswers[]>}
 */
export function reviewsAnswersList(projectId) {
  return invoke("reviews_answers_list", { projectId });
}

/**
 * What the agents of the sent reviews of the project's plan answered,
 * as `reviewsAnswersList`.
 * @param {string} projectId
 * @param {string} plan the plan's folder name
 * @returns {Promise<ReviewAnswers[]>}
 */
export function reviewsAnswersListInPlan(projectId, plan) {
  return invoke("reviews_answers_list_in_plan", { projectId, plan });
}

/**
 * What a sent review's agent answered.
 * @param {string} reviewId
 * @returns {Promise<ReviewAnswers>}
 */
export function reviewsAnswersGet(reviewId) {
  return invoke("reviews_answers_get", { reviewId });
}

/**
 * Sends a reply to a comment, or with no comment a message about the
 * whole review, to the review's agent. With `followLine`, a reply first
 * moves its comment to where its line is now, when it moved or changed.
 * @param {string} reviewId
 * @param {string | null} commentId
 * @param {string} body
 * @param {{followLine?: boolean}} [options]
 * @returns {Promise<ReviewMessage>}
 */
export function reviewsMessagesCreate(reviewId, commentId, body, { followLine = false } = {}) {
  return invoke("reviews_messages_create", { reviewId, message: { comment_id: commentId, body, follow_line: followLine } });
}

/**
 * A draft comment's new body.
 * @param {string} id
 * @param {string} body
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsUpdate(id, body) {
  return invoke("reviews_comments_update", { id, body });
}

/**
 * Deletes a draft comment.
 * @param {string} id
 */
export function reviewsCommentsDelete(id) {
  return invoke("reviews_comments_delete", { id });
}

/**
 * Marks a sent comment resolved, or not resolved again.
 * @param {string} id
 * @param {boolean} resolved
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsResolve(id, resolved) {
  return invoke("reviews_comments_resolve", { id, resolved });
}

/**
 * A new project and its worktree, made on the server's machine.
 * @param {ProjectNew} project
 * @returns {Promise<Project>}
 */
export function projectsCreate(project) {
  return invoke("projects_create", { project });
}

/**
 * Commits every change in the project's worktree, on the server.
 * @param {string} projectId
 * @param {CommitNew} commit
 * @returns {Promise<CommitCreated>}
 */
export function projectsCommitsCreate(projectId, commit) {
  return invoke("projects_commits_create", { projectId, commit });
}

/**
 * The project's worktree, read on the server: whether its folder is
 * gone, and its git status, null when git could not tell. Null when the
 * project is merged or closed.
 * @typedef {{worktree_missing: boolean, git: GitStatus | null}} ProjectGitStatus
 * @param {string} projectId
 * @returns {Promise<ProjectGitStatus | null>}
 */
export function projectsGitStatusesGet(projectId) {
  return invoke("projects_git_statuses_get", { projectId });
}

/**
 * Rebases the project's branch onto its base branch, on the server.
 * @param {string} projectId
 * @returns {Promise<RebaseCreated>}
 */
export function projectsRebasesCreate(projectId) {
  return invoke("projects_rebases_create", { projectId });
}

/**
 * Merges the project into its base branch, a fast-forward, then removes
 * its worktree and branch and stops its agents, on the server.
 * @param {string} projectId
 * @returns {Promise<Project>}
 */
export function projectsMerge(projectId) {
  return invoke("projects_merge", { id: projectId });
}

/**
 * Removes the project's worktree, keeping its branch, and stops its
 * agents, on the server.
 * @param {string} projectId
 * @returns {Promise<Project>}
 */
export function projectsClose(projectId) {
  return invoke("projects_close", { id: projectId });
}

/**
 * @typedef {{owner: string, name: string, number: number}} PullRequestLink
 * @typedef {{link: PullRequestLink, repository: {path: string, label: string, artifacts_directory: string} | null}} RepositoryMatch
 * @typedef {{community_id: string, url: string, repository_path: string}} PullRequestFetch
 * @typedef {{number: number, title: string, url: string, state: "open" | "closed" | "merged", head_branch: string, base_branch: string, cross_repository: boolean}} PullRequest
 * @typedef {{branch: string, outcome: "created" | "up_to_date" | "fast_forwarded" | "kept_local", reason?: string}} FetchedBranch
 * @typedef {{pull_request: PullRequest, branches: FetchedBranch[]}} PullRequestFetched
 * @typedef {{stack_number: number | null, pull_requests: PullRequest[], branches: FetchedBranch[], existing_projects: {number: number, project: Project}[]}} PullRequestStack
 * @typedef {{community_id: string, repository_path: string, pull_requests: PullRequest[]}} PullRequestProjectsNew
 * @typedef {{number: number, project: Project | null, existing: boolean, error: string | null}} PullRequestProject
 */

// New project from a pull request: git and gh run on the server, see
// core/src/app/pull_requests.rs.

/**
 * Whether the GitHub CLI, gh, is installed on the server. It is optional:
 * New project offers a pull request's link only once it is.
 * @returns {Promise<{installed: boolean}>}
 */
export function githubCliGet() {
  return invoke("github_cli_get");
}

/**
 * The pasted link read, and the repository listed in Settings that it
 * belongs to, if one is.
 * @param {string} communityId
 * @param {string} url
 * @returns {Promise<RepositoryMatch>}
 */
export function pullRequestsMatchRepository(communityId, url) {
  return invoke("pull_requests_match_repository", { communityId, url });
}

/**
 * Reads the pull request with gh and fetches its head and base branches,
 * on the server.
 * @param {PullRequestFetch} fetch
 * @returns {Promise<PullRequestFetched>}
 */
export function pullRequestsFetch(fetch) {
  return invoke("pull_requests_fetch", { fetch });
}

/**
 * The stack the pull request is in, bottom to top, or the pull request
 * alone, with the other open ones' branches fetched, on the server.
 * @param {PullRequestFetch} fetch
 * @returns {Promise<PullRequestStack>}
 */
export function pullRequestsFetchStack(fetch) {
  return invoke("pull_requests_fetch_stack", { fetch });
}

/**
 * A project for each open pull request, in order, or the active one
 * already on its branch. One that can't be made says why, and the rest
 * are still made.
 * @param {PullRequestProjectsNew} projects
 * @returns {Promise<PullRequestProject[]>}
 */
export function pullRequestsCreateProjects(projects) {
  return invoke("pull_requests_create_projects", { projects });
}

/**
 * @typedef {{id: string, project_id: string, user_id: string, name: string, agent: "claude" | "codex", terminal: "tmux" | "rex", terminal_session_id: string, terminal_block_id: string | null, agent_session_id: string | null, port: number, inserted_at: string, updated_at: string, version: number}} Agent
 * @typedef {{name: string, agent: "claude" | "codex", terminal: "tmux" | "rex"}} AgentNew
 * @typedef {"busy" | "idle" | "running" | "no_agent" | "stopped" | "unknown"} AgentStatus
 * @typedef {{agent_id: string, status: AgentStatus, status_updated_at: number | null, agent_session_id: string | null, last_message: string | null}} AgentLiveStatus
 * @typedef {{text: string, truncated: boolean}} ToolText
 * @typedef {{type: "text", html: string, markdown: string} | {type: "plain_text", text: ToolText} | {type: "thinking", text: string} | {type: "tool_use", id: string, name: string, summary: string, input: ToolText, result: {output: ToolText, is_error: boolean} | null} | {type: "tool_result", tool_use_id: string | null, result: {output: ToolText, is_error: boolean}}} MessagePart
 * @typedef {{id: string, role: "user" | "assistant" | "note", timestamp: string | null, note: {kind: string, summary: string} | null, parts: MessagePart[]}} Message
 * @typedef {{prompts: number, assistant_messages: number, notes: number, thinking_blocks: number, tool_calls: number, failed_tool_calls: number, tool_calls_without_result: number, tool_calls_by_name: {name: string, count: number}[], started_at: string | null, last_message_at: string | null}} MessagesSummary
 * @typedef {{agent: "claude" | "codex", path: string, has_tool_results: boolean, messages: Message[], summary: MessagesSummary, context_usage: {used_tokens: number, window_tokens: number | null, percent_used: number | null} | null, model: string | null}} Transcript
 * @typedef {{status: AgentLiveStatus, transcript: Transcript | null}} AgentMessages
 * @typedef {{prompt: string}} PromptNew
 * @typedef {{media_type: string, data_base64: string, file_name: string}} PromptFileNew
 * @typedef {{path: string}} PromptFile
 * @typedef {{outcome: "focused" | "opened"}} TerminalWindow
 */

// Agents are online: each call asks the server at once.

/**
 * The terminals agents can start in on the server, Rex first when it is
 * installed there.
 * @returns {Promise<("tmux" | "rex")[]>}
 */
export function agentsTerminalsList() {
  return invoke("agents_terminals_list");
}

/**
 * @param {string} id
 * @returns {Promise<Agent>}
 */
export function agentsGet(id) {
  return invoke("agents_get", { id });
}

/**
 * Stops the agent: ends its terminal on the server's machine and deletes
 * it. The server takes it from the apps alone, by their bearer token.
 * @param {string} id
 * @returns {Promise<void>}
 */
export function agentsDelete(id) {
  return invoke("agents_delete", { id });
}

/**
 * The agent's live status and its messages, read from its transcript
 * on the server's machine.
 * @param {string} agentId
 * @returns {Promise<AgentMessages>}
 */
export function agentsMessagesList(agentId) {
  return invoke("agents_messages_list", { agentId });
}

/**
 * Types the prompt into the agent's terminal on the server's machine.
 * The server takes it from the apps alone, by their bearer token.
 * @param {string} agentId
 * @param {PromptNew} prompt
 * @returns {Promise<void>}
 */
export function agentsPromptsCreate(agentId, prompt) {
  return invoke("agents_prompts_create", { agentId, prompt });
}

/**
 * Saves a file pasted, dropped or attached in a prompt in the project's
 * artifacts directory on the server's machine, and answers its path.
 * @param {string} agentId
 * @param {PromptFileNew} file
 * @returns {Promise<PromptFile>}
 */
export function agentsPromptFilesCreate(agentId, file) {
  return invoke("agents_prompt_files_create", { agentId, file });
}

/**
 * Continue: starts a new terminal for a stopped agent on the server's
 * machine, resuming its session, and answers the agent with the new
 * terminal's ids.
 * @param {string} agentId
 * @returns {Promise<Agent>}
 */
export function agentsTerminalsCreate(agentId) {
  return invoke("agents_terminals_create", { agentId });
}

/**
 * @typedef {"claude" | "codex" | "custom"} QuickAgentCommand
 * @typedef {{command: QuickAgentCommand, custom_command: string, working_directory: string, files_directory: string}} QuickAgentSettings
 * @typedef {{command: QuickAgentCommand, program: "claude" | "codex", terminal: "tmux" | "rex", terminal_session_id: string, terminal_block_id: string | null, agent_session_id: string | null, started_at: string}} QuickAgentTerminal
 * @typedef {{settings: QuickAgentSettings, terminal: QuickAgentTerminal | null, status: AgentLiveStatus | null}} QuickAgent
 */

// The Quick Agent, one agent always running on the server, which the
// desktop app's window shows. Each call asks the server at once, by the
// bearer token alone.

/**
 * The Quick Agent's settings, and the terminal it runs in with its status
 * once it has started.
 * @returns {Promise<QuickAgent>}
 */
export function quickAgentGet() {
  return invoke("quick_agent_get");
}

/**
 * Saves the Quick Agent's settings on the server; Restart uses them.
 * @param {QuickAgentSettings} settings
 * @returns {Promise<QuickAgent>}
 */
export function quickAgentUpdate(settings) {
  return invoke("quick_agent_update", { settings });
}

/**
 * The Quick Agent's live status and messages. The server starts it first
 * when it isn't running.
 * @returns {Promise<AgentMessages>}
 */
export function quickAgentMessagesList() {
  return invoke("quick_agent_messages_list");
}

/**
 * Types the prompt into the Quick Agent's terminal. Clear sends `/clear`.
 * @param {PromptNew} prompt
 * @returns {Promise<void>}
 */
export function quickAgentPromptsCreate(prompt) {
  return invoke("quick_agent_prompts_create", { prompt });
}

/**
 * Saves a file pasted, dropped or attached in a prompt to the Quick Agent
 * in its files directory on the server, and answers its path.
 * @param {PromptFileNew} file
 * @returns {Promise<PromptFile>}
 */
export function quickAgentPromptFilesCreate(file) {
  return invoke("quick_agent_prompt_files_create", { file });
}

/**
 * Restart: ends the Quick Agent's terminal and starts a new one, as a new
 * session, with the settings saved.
 * @returns {Promise<QuickAgent>}
 */
export function quickAgentTerminalsCreate() {
  return invoke("quick_agent_terminals_create");
}

/**
 * Show terminal: brings the Quick Agent's terminal to the front on the
 * server's machine.
 * @returns {Promise<TerminalWindow>}
 */
export function quickAgentTerminalWindowsCreate() {
  return invoke("quick_agent_terminal_windows_create");
}

/**
 * Show in terminal: brings the agent's terminal to the front on the
 * server's machine.
 * @param {string} agentId
 * @returns {Promise<TerminalWindow>}
 */
export function agentsTerminalWindowsCreate(agentId) {
  return invoke("agents_terminal_windows_create", { agentId });
}

/**
 * The live status of each of the project's agents, looked up on the
 * server's machine.
 * @param {string} projectId
 * @returns {Promise<AgentLiveStatus[]>}
 */
export function agentsStatusesList(projectId) {
  return invoke("agents_statuses_list", { projectId });
}

/**
 * The project's agents, newest first.
 * @param {string} projectId
 * @returns {Promise<Agent[]>}
 */
export function agentsList(projectId) {
  return invoke("agents_list", { projectId });
}

/**
 * A new agent in the project's worktree, its terminal started on the
 * server's machine.
 * @param {string} projectId
 * @param {AgentNew} agent
 * @returns {Promise<Agent>}
 */
export function agentsCreate(projectId, agent) {
  return invoke("agents_create", { projectId, agent });
}

/** @param {string} communityId the community whose posts to list */
export function postsList(communityId) {
  return invoke("posts_list", { communityId });
}

/** @param {string} id */
export function postsGet(id) {
  return invoke("posts_get", { id });
}

/**
 * @param {string} body
 * @param {string[]} communityIds the communities the post is in
 */
export function postsCreate(body, communityIds) {
  return invoke("posts_create", { body, communityIds });
}

/**
 * @param {string} id
 * @param {string} body
 * @param {string[]} communityIds the communities the post is in, exactly
 */
export function postsUpdate(id, body, communityIds) {
  return invoke("posts_update", { id, body, communityIds });
}

/**
 * A page of the files the user sees on this device whose names contain
 * `name` in any case, of one of `content_types` (any for none), newest
 * first: `{total, files}`, each file
 * `{file, creator, communities, shown_as, state, error}`.
 * @param {{community_id: string, name?: string, content_types?: string[], offset?: number, limit: number}} filter in the community, at most 500 at once
 */
export function filesList(filter) {
  return invoke("files_list", { filter });
}

/** How long a search waits for a pause in typing: each a local read. */
export const searchWaitMs = 50;

/**
 * The files the user sees on this device with any of these checksums,
 * up to 500 at once.
 * @param {string[]} sha256s
 */
export function filesDuplicatesList(sha256s) {
  return invoke("files_duplicates_list", { sha256s });
}

/** @param {string} id */
export function filesGet(id) {
  return invoke("files_get", { id });
}

/**
 * @param {string} id
 * @param {string} name
 * @param {string[]} communityIds its communities among the user's, exactly
 */
export function filesUpdate(id, name, communityIds) {
  return invoke("files_update", { id, name, communityIds });
}

/** @param {string} id */
export function filesDelete(id) {
  return invoke("files_delete", { id });
}

/** How many files a page creates at once: one, each a local write. */
export const filesCreateAtOnce = 1;

/**
 * Creates the file the person picked: kept on this device at once, and
 * sent to the server by the next sync; answers the file. The bytes are
 * the command's body, the name, the type and the communities its headers.
 * @param {File} file
 * @param {string} name
 * @param {string[]} communityIds the communities the file is in, one at least
 * @param {(fraction: number) => void} [_onProgress] nothing to wait for here
 * @param {string} [_sha256] worked out again in Rust, from the bytes it keeps
 */
export async function filesCreate(file, name, communityIds, _onProgress, _sha256) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  const headers = {
    "x-file-name": encodeURIComponent(name),
    "x-file-content-type": file.type,
    "x-file-community-ids": communityIds.join(","),
  };
  return invoke("files_create", bytes, { headers });
}

/**
 * The copies this device keeps of files the server holds too.
 * @returns {Promise<{count: number, bytes: number} | null>}
 */
export function filesCacheGet() {
  return invoke("files_cache_get");
}

/** Removes those copies; each is fetched again when next shown. */
export function filesCacheDelete() {
  return invoke("files_cache_delete");
}

/** Whether this device copies an image to the clipboard. */
export function filesCopySupported() {
  return invoke("files_copy_supported");
}

/**
 * Copies the image to the clipboard.
 * @param {string} id
 */
export function filesCopy(id) {
  return invoke("files_copy", { id });
}

/** Whether this device saves a copy of a file outside the app. */
export function filesDownloadSupported() {
  return invoke("files_download_supported");
}

/**
 * Saves a copy of the file in the Downloads folder.
 * @param {string} id
 * @returns {Promise<string | null>} where it was saved
 */
export function filesDownload(id) {
  return invoke("files_download", { id });
}

/**
 * Where a page reads the file's bytes from: the app's `files` protocol,
 * which serves the copy on this device.
 * @param {string} id
 */
export function filesContentUrl(id) {
  return convertFileSrc(id, "files");
}

/**
 * The communities the user sees that pass the filter, by name, each with
 * the user's membership when they are in it: `{total, rows, permitted_ids}`,
 * see docs/design/search.md.
 * @param {{name?: string, membership?: "all" | "mine", offset?: number, limit: number}} filter at most 500 at once
 */
export function communitiesList(filter) {
  return invoke("communities_list", { filter });
}

/** One community, `{row: {community, membership}, permitted_ids}`. @param {string} id */
export function communitiesGet(id) {
  return invoke("communities_get", { id });
}

/**
 * A page of the community's feed, newest first: `{rows, viewed_until, next}`.
 * Offline, the kinds this device holds.
 * @param {string} communityId
 * @param {{before?: {at: string, id: string} | null, kinds?: string[], limit?: number}} [filter]
 */
export function communitiesFeedGet(communityId, { before = null, kinds = [], limit = 50 } = {}) {
  return invoke("communities_feed_get", { communityId, filter: { before, kinds, limit } });
}

/**
 * How many of the community's newest items the person has not seen, `{count}`.
 * @param {string} communityId
 */
export function communitiesFeedUnseenCount(communityId) {
  return invoke("communities_feed_unseen_count", { communityId });
}

/**
 * A page of the person's own feed, what others did with what they made.
 * @param {{before?: {at: string, id: string} | null, kinds?: string[], limit?: number}} [filter]
 */
export function personalFeedGet({ before = null, kinds = [], limit = 50 } = {}) {
  return invoke("personal_feed_get", { filter: { before, kinds, limit } });
}

/** How many of the newest items of the person's own feed they have not seen, `{count}`. */
export function personalFeedUnseenCount() {
  return invoke("personal_feed_unseen_count");
}

/**
 * Moves how far the person has seen a feed to the newest item shown: their
 * own, so offline.
 * @param {"community" | "personal"} feed
 * @param {string | null} communityId the community of a community's feed
 * @param {string} viewedUntil
 */
export function feedsViewedUpdate(feed, communityId, viewedUntil) {
  return invoke("feeds_viewed_update", { feed, communityId, viewedUntil });
}

/**
 * A community: its name, who sees it, `public` or `private`, and how
 * others join, `open`, `request` or `invite`.
 * @param {{name: string, visibility: string, join_policy: string}} community
 */
export function communitiesCreate(community) {
  return invoke("communities_create", { new: community });
}

/**
 * Writes the fields given over the community, an admin's: its name, who
 * sees it, `public` or `private`, and how others join, `open`,
 * `request` or `invite`.
 * @param {string} id
 * @param {{name?: string, visibility?: string, join_policy?: string}} fields
 */
export function communitiesUpdate(id, fields) {
  return invoke("communities_update", { id, fields });
}

/**
 * Writes the community's settings, whole: an admin's.
 * @param {string} id
 * @param {Record<string, unknown>} settings
 */
export function communitiesSettingsUpdate(id, settings) {
  return invoke("communities_settings_update", { id, settings });
}

/** @param {string} id */
export function communitiesDelete(id) {
  return invoke("communities_delete", { id });
}

/**
 * Invites the email to the community, an admin's; the server mails it
 * the link.
 * @param {string} communityId
 * @param {string} email
 */
export function invitesCreate(communityId, email) {
  return invoke("invites_create", { communityId, new: { email } });
}

/** The invites to the person's email, each `{invite, community, created_by}`. */
export function invitesList() {
  return invoke("invites_list");
}

/** @param {string} code a link's */
export function invitesGetByCode(code) {
  return invoke("invites_get_by_code", { code });
}

/** Joins the community of the invite a link's code is for. @param {string} code */
export function invitesAcceptByCode(code) {
  return invoke("invites_accept_by_code", { code });
}

/** Joins the invite's community. @param {string} id */
export function invitesAccept(id) {
  return invoke("invites_accept", { id });
}

/** @param {string} id */
export function invitesDecline(id) {
  return invoke("invites_decline", { id });
}

/** Asks to join the community, one whose join policy is `request`. @param {string} communityId */
export function joinRequestsCreate(communityId) {
  return invoke("join_requests_create", { communityId });
}

/** The person's requests waiting. */
export function joinRequestsList() {
  return invoke("join_requests_list");
}

/** @param {string} id one of the person's requests */
export function joinRequestsCancel(id) {
  return invoke("join_requests_cancel", { id });
}

/** The community's requests waiting, each `{request, user}`, an admin's. @param {string} communityId */
export function joinRequestsListOfCommunity(communityId) {
  return invoke("join_requests_list_of_community", { communityId });
}

/** Its person joins. @param {string} id */
export function joinRequestsApprove(id) {
  return invoke("join_requests_approve", { id });
}

/** @param {string} id */
export function joinRequestsDecline(id) {
  return invoke("join_requests_decline", { id });
}

/** @param {string} communityId */
export function membershipsCreate(communityId) {
  return invoke("memberships_create", { communityId });
}

/** @param {string} communityId */
export function membershipsDelete(communityId) {
  return invoke("memberships_delete", { communityId });
}

/** A community's members, `{rows, permitted_ids}`. @param {string} communityId */
export function membershipsList(communityId) {
  return invoke("memberships_list", { communityId });
}

/**
 * @param {string} id
 * @param {string} role
 */
export function membershipsUpdate(id, role) {
  return invoke("memberships_update", { id, role });
}

/** @param {string} id */
export function postsDelete(id) {
  return invoke("posts_delete", { id });
}

/**
 * Takes the post out of the community: an admin's, for another's post.
 * @param {string} postId
 * @param {string} communityId
 */
export function postsCommunitiesDelete(postId, communityId) {
  return invoke("posts_communities_delete", { postId, communityId });
}

/**
 * The post's reactions in the community, counted and each with who
 * gave it, and which the person may take back.
 * @param {string} postId
 * @param {string} communityId
 */
export function postsReactionsList(postId, communityId) {
  return invoke("posts_reactions_list", { postId, communityId });
}

/**
 * Gives a reaction to the post in the community, `{emoji}` or `{file}`:
 * the person's own, so offline.
 * @param {string} postId
 * @param {string} communityId
 * @param {{emoji: string} | {file: string}} reaction
 */
export function postsReactionsCreate(postId, communityId, reaction) {
  return invoke("posts_reactions_create", { postId, communityId, reaction });
}

/**
 * Takes the reaction back: the person's own offline, another's online.
 * @param {string} _postId
 * @param {string} id
 */
export function postsReactionsDelete(_postId, id) {
  return invoke("posts_reactions_delete", { id });
}

/**
 * The file's reactions in the community, counted and each with who
 * gave it, and which the person may take back.
 * @param {string} fileId
 * @param {string} communityId
 */
export function filesReactionsList(fileId, communityId) {
  return invoke("files_reactions_list", { fileId, communityId });
}

/**
 * Gives a reaction to the file in the community, `{emoji}` or `{file}`:
 * the person's own, so offline.
 * @param {string} fileId
 * @param {string} communityId
 * @param {{emoji: string} | {file: string}} reaction
 */
export function filesReactionsCreate(fileId, communityId, reaction) {
  return invoke("files_reactions_create", { fileId, communityId, reaction });
}

/**
 * Takes the reaction back: the person's own offline, another's online.
 * @param {string} _fileId
 * @param {string} id
 */
export function filesReactionsDelete(_fileId, id) {
  return invoke("files_reactions_delete", { id });
}

// Comments are online: each call asks the server at once.

/**
 * The post's comments written in the community.
 * @param {string} postId
 * @param {string} communityId
 */
export function commentsList(postId, communityId) {
  return invoke("comments_list", { postId, communityId });
}

/**
 * Writes a comment on the post, in one of its communities.
 * @param {string} postId
 * @param {string} communityId
 * @param {string} body
 */
export function commentsCreate(postId, communityId, body) {
  return invoke("comments_create", { postId, communityId, body });
}

/**
 * @param {string} id
 * @param {string} body
 */
export function commentsUpdate(id, body) {
  return invoke("comments_update", { id, body });
}

/** @param {string} id */
export function commentsDelete(id) {
  return invoke("comments_delete", { id });
}

/** One sync now: the report, or the error as the message. */
export function syncRun() {
  return invoke("sync_run");
}

/**
 * Works offline, or online again, which syncs at once.
 * @param {boolean} offline
 */
export function syncSetOffline(offline) {
  return invoke("sync_set_offline", { offline });
}

/** Whether working offline, what waits, what conflicted, where the pull is. */
export function syncStatus() {
  return invoke("sync_status");
}

/**
 * Every table's mode and owner, `{table, mode, owner}`: what this device
 * holds of it, and who may change its rows offline.
 */
export function syncModesList() {
  return invoke("sync_modes_list");
}

/**
 * Calls back after every sync with `{report, error, online}`.
 * @param {(outcome: unknown) => void} callback
 * @returns {() => void} stops listening
 */
export function onSynced(callback) {
  const stopping = listen("synced", (event) => callback(event.payload));
  return () => {
    stopping.then((stop) => stop());
  };
}

export function conflictsList() {
  return invoke("conflicts_list");
}

export function pendingChangesList() {
  return invoke("pending_changes_list");
}

/** @param {string} id */
export function conflictsReapply(id) {
  return invoke("conflicts_reapply", { id });
}

/**
 * Sends a refused change again as it was.
 * @param {string} id
 */
export function conflictsTryAgain(id) {
  return invoke("conflicts_try_again", { id });
}

/** @param {string} id */
export function conflictsDelete(id) {
  return invoke("conflicts_delete", { id });
}

// The Quick Agent's window, the desktop app's second window
// (../../quick-picker/), on macOS.

/** Closes the Quick Agent's window. */
export function quickPickerClose() {
  return invoke("quick_picker_close");
}

/** Opens the Quick Agent's window near the top of the screen, as its shortcut does. */
export function quickPickerOpen() {
  return invoke("quick_picker_open");
}

/** Closes the window and brings the app's window to the front, where a sign-in starts. */
export function quickPickerOpenApp() {
  return invoke("quick_picker_open_app");
}

/**
 * The shortcut that opens the Quick Agent's window on this device.
 * @typedef {{shortcut: string, label: string, error: string | null}} QuickPickerShortcut
 * @returns {Promise<QuickPickerShortcut>}
 */
export function quickPickerShortcutGet() {
  return invoke("quick_picker_shortcut_get");
}

/**
 * Opens the window with another shortcut on this device, like
 * `control+super+KeyT`.
 * @param {string} shortcut
 * @returns {Promise<QuickPickerShortcut>}
 */
export function quickPickerShortcutUpdate(shortcut) {
  return invoke("quick_picker_shortcut_update", { shortcut });
}

/**
 * Calls back each time the Quick Agent's window opens.
 * @param {() => void} callback
 * @returns {() => void} stops listening
 */
export function onQuickPickerOpened(callback) {
  const stopping = listen("quick-picker-opened", () => callback());
  return () => {
    stopping.then((stop) => stop());
  };
}

/**
 * The setup guide at a moment: whether it opens, its steps in order, and
 * the keys of the required steps not done.
 * @typedef {{key: string, required: boolean, scope: "device" | "account", checked: boolean, status: "pending" | "done" | "skipped"}} SetupGuideStep
 * @typedef {{shown: boolean, steps: SetupGuideStep[], required_pending: string[]}} SetupGuide
 * @param {"app_opened" | "signed_in" | "settings_page" | "required_check"} moment
 * @returns {Promise<SetupGuide>}
 */
export function setupGuideGet(moment) {
  return invoke("setup_guide_get", { moment });
}

/**
 * Marks a step done or skipped: of the device, or of the active account.
 * @param {string} key
 * @param {"device" | "account"} scope
 * @param {"done" | "skipped"} status
 */
export function setupGuideStepsUpdate(key, scope, status) {
  return invoke("setup_guide_steps_update", { key, scope, status });
}

/** The app's version, such as `0.1.0`: one for every release. */
export function versionGet() {
  return invoke("version_get");
}

/**
 * Opens a public page, `home`, `terms` or `privacy`, in the system browser, since
 * the app never shows one (../../../../tauri/src/public_pages.rs), in the
 * language the pages show.
 * @param {"home" | "terms" | "privacy"} page
 * @param {string} locale
 */
export function publicPagesOpen(page, locale) {
  return invoke("public_pages_open", { page, locale });
}

/** Mails the signed-in person the code that confirms deleting their account. */
export function accountsDeletionsCodeCreate() {
  return invoke("accounts_deletions_code_create");
}

/**
 * What deleting the signed-in person's account would do to their
 * communities: `{needing_an_admin, deleted_with_account}`.
 * @returns {Promise<{needing_an_admin: {id: string, name: string}[], deleted_with_account: {id: string, name: string}[]}>}
 */
export function accountsDeletionsPreview() {
  return invoke("accounts_deletions_preview");
}

/**
 * Deletes the account with the mailed code, then removes it from this
 * device (../../../../tauri/src/deletions.rs).
 * @param {string | null} code
 */
export function accountsDeletionsCreate(code) {
  return invoke("accounts_deletions_create", { code: code ?? "" });
}

/**
 * A digest's link opens in the browser, never in the app.
 * @param {string} _token
 */
export function accountsUnsubscribesCreate(_token) {
  return Promise.reject(new Error("an email's link is opened in the browser"));
}

// A phone's store (../../../../tauri/src/store_transactions.rs): its
// sheet, then the server records the proof, then the store's
// transaction is finished.

/** The store this app sells through: `app_store`, `play_store`, or `stripe` on the desktop. */
export function accountsStoreGet() {
  return invoke("accounts_store_get");
}

/**
 * The store's sheet for the price: `{purchase}` or `{subscription}` once
 * the server has it, else `{cancelled: true}` or `{pending: true}`.
 * @param {string} priceId
 */
export function accountsStoreTransactionsCreate(priceId) {
  return invoke("accounts_store_transactions_create", { priceId });
}

/** Restore purchases: `{recorded, refused}`. */
export function accountsStoreTransactionsRestore() {
  return invoke("accounts_store_transactions_restore");
}

/** The store's own page of subscriptions. */
export function accountsSubscriptionsManageOpen() {
  return invoke("accounts_subscriptions_manage_open");
}
