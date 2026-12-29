// app_core over the web server's JSON API (../../../../axum/src/). An
// error answer, `{"error": "..."}`, is thrown with its message and its
// `status`, as a FormError with the fields' messages when it has
// `"errors"`, and with its `code` and `entitlement` when it has them. An answer that is not JSON is thrown too, naming the
// request, so a server without the route never passes for one with it.
import { t } from "ttag";
import { accountsSignInProviderUrl } from "../routes.js";
import { FormError } from "./form_error.js";
import { sha256Of } from "./checksums.js";
import { putFile } from "./uploads.js";
import { updatesListen, updatesSignedIn } from "./updates.js";

/**
 * @param {string} method
 * @param {string} path
 * @param {unknown} [body] sent as JSON
 */
async function send(method, path, body) {
  const response = await fetch(path, {
    method,
    headers: { Accept: "application/json", ...(body === undefined ? {} : { "Content-Type": "application/json" }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw await errorOf(response);
  if (response.status === 204) return undefined;
  const contentType = response.headers.get("Content-Type") ?? "";
  if (!contentType.includes("application/json")) {
    throw new Error(`The server answered ${method} ${path} with ${contentType || "nothing"}, not JSON`);
  }
  return response.json();
}

/** @param {Response} response */
async function errorOf(response) {
  return Object.assign(await errorWithMessageOf(response), { status: response.status });
}

/** @param {Response} response */
async function errorWithMessageOf(response) {
  try {
    const { error, errors, code, entitlement } = await response.json();
    if (errors) return new FormError(error, errors);
    if (typeof error === "string") return Object.assign(new Error(error), { code, entitlement });
  } catch {
    // Not the API's JSON: fall back to the status
  }
  return new Error(`${response.status} ${response.statusText}`);
}

/** @param {string} id */
const postPath = (id) => `/api/posts/${encodeURIComponent(id)}`;

/**
 * The user signed in, whom the server takes the request to be from; null
 * when nobody is. The stream of updates follows it, see `updates.js`.
 */
export async function currentUserGet() {
  try {
    const user = await send("GET", "/api/users/current");
    updatesSignedIn(true);
    return user;
  } catch (problem) {
    // 410: the account of this browser's cookie was deleted
    if ([401, 410].includes(/** @type {{status?: number}} */ (problem).status ?? 0)) {
      updatesSignedIn(false);
      return null;
    }
    throw problem;
  }
}

/**
 * The signed-in user's new name.
 * @param {string} name
 */
export function currentUserUpdate(name) {
  return send("PUT", "/api/users/current", { name });
}

/** The community the person works in, kept by this browser; null when they are in none. */
export function currentCommunityGet() {
  return send("GET", "/api/communities/current");
}

/** The keys of the feature flags on for the person in the community they work in. @returns {Promise<string[]>} */
export function featureFlagsCurrentList() {
  return send("GET", "/api/feature-flags/current");
}

/** @param {string} communityId one the person is a member of */
export function currentCommunityUpdate(communityId) {
  return send("PUT", "/api/communities/current", { community_id: communityId });
}

/**
 * Where to PUT the picture the person picked, once the server takes it.
 * @param {string} contentType
 * @param {number} size in bytes
 * @returns {Promise<{upload_url: string, content_type: string, key: string}>}
 */
export function avatarsUploadsCreate(contentType, size) {
  return send("POST", "/api/users/current/avatar/uploads", { content_type: contentType, size });
}

/**
 * Makes the uploaded file the user's picture; answers the user.
 * @param {string} key
 */
export function avatarsUpdate(key) {
  return send("PUT", "/api/users/current/avatar", { key });
}

// A sign-in, a sign-up for an email with no account, emails a code and
// answers `{pending}`. The code answers what the last step is, and that
// step answers the user and sets the cookie the browser sends from then
// on, or, with a device's challenge, `{code}` for the device and no
// cookie. A sign-out clears the cookie.

/**
 * What finishes a sign-in: the session, or a device's code.
 * @typedef {{user: {id: string, name: string}, email: string, token: string} | {code: string}} SignInFinished
 */

/**
 * What a matched code answers: the last step's pending token, and
 * whether it makes the account.
 * @typedef {{pending: string, new_account: boolean}} CodeMatched
 */

/**
 * @param {string} email
 * @returns {Promise<{pending: string}>}
 */
export function accountsSignIn(email) {
  return send("POST", "/api/accounts/sign-in", { email });
}

/**
 * @param {string} pending
 * @param {string} code the six digits emailed
 * @returns {Promise<CodeMatched>}
 */
export function accountsCode(pending, code) {
  return send("POST", "/api/accounts/code", { pending, code });
}

/**
 * The last step: makes a new account, or signs in to one.
 * @param {string} pending the one the code answered
 * @param {string} [challenge] the device's, when it opened this page
 * @param {boolean} [keepSignedIn] whether the browser stays signed in after it closes
 * @returns {Promise<SignInFinished>}
 */
export function accountsSignInConfirm(pending, challenge, keepSignedIn = false) {
  return send("POST", "/api/accounts/sign-in/confirm", { pending, challenge: challenge || null, keep_signed_in: keepSignedIn });
}

/**
 * A sign-in with the account's password in place of an emailed code.
 * @param {string} email
 * @param {string} password
 * @param {string} [challenge] the device's, when it opened this page
 * @param {boolean} [keepSignedIn] whether the browser stays signed in after it closes
 * @returns {Promise<SignInFinished>}
 */
export function accountsSignInPassword(email, password, challenge, keepSignedIn = false) {
  return send("POST", "/api/accounts/sign-in/password", { email, password, challenge: challenge || null, keep_signed_in: keepSignedIn });
}

/**
 * @typedef {{id: string, user_id: string, provider: string, subject: string, email: string, inserted_at: string, updated_at: string, last_signed_in_at: string}} Identity
 */

/**
 * The signed-in person's ways to log in with Apple, Google and GitHub,
 * oldest first.
 * @returns {Promise<Identity[]>}
 */
export function accountsIdentitiesList() {
  return send("GET", "/api/accounts/current/identities");
}

/**
 * Connects the provider to the signed-in account: a full page load of
 * the server's route, which goes to the provider and comes back to the
 * Ways to log in page.
 * @param {string} provider
 * @returns {Promise<void>}
 */
export function accountsIdentitiesConnect(provider) {
  window.location.assign(accountsSignInProviderUrl(provider, { connect: true }));
  return Promise.resolve();
}

/**
 * Disconnects one of the signed-in person's ways to log in.
 * @param {string} id
 * @returns {Promise<Identity>}
 */
export function accountsIdentitiesDelete(id) {
  return send("DELETE", `/api/accounts/current/identities/${encodeURIComponent(id)}`);
}

/**
 * Whether the signed-in person has a password.
 * @returns {Promise<{is_set: boolean}>}
 */
export function accountsPasswordGet() {
  return send("GET", "/api/accounts/current/password");
}

/**
 * The signed-in person's password, their first or a new one; their
 * email is told.
 * @param {string} password
 */
export function accountsPasswordUpdate(password) {
  return send("PUT", "/api/accounts/current/password", { password });
}

/**
 * The signed-in person's preferences: `locale`, the language chosen, and
 * `theme`, the theme chosen, each null to follow the device; and
 * `notifications_email`, how often they are emailed what they missed,
 * `daily` or `off`, null for `daily`; and `notifications_push`, whether
 * their phones are pushed what is for them, `on` or `off`, null for `on`.
 * @returns {Promise<{locale: string | null, theme: string | null, notifications_email: string | null, notifications_push: string | null}>}
 */
export function accountsPreferencesGet() {
  return send("GET", "/api/accounts/current/preferences");
}

/**
 * One of the signed-in person's preferences, null for its default, then
 * all of them.
 * @param {"locale" | "theme" | "notifications_email" | "notifications_push"} key
 * @param {unknown} value
 * @returns {Promise<{locale: string | null, theme: string | null, notifications_email: string | null, notifications_push: string | null}>}
 */
export function accountsPreferencesUpdate(key, value) {
  return send("PUT", "/api/accounts/current/preferences", { key, value });
}

/**
 * A new code emailed for the pending sign-in; the old one stops working.
 * @param {string} pending
 */
export function accountsCodeResend(pending) {
  return send("POST", "/api/accounts/code/resend", { pending });
}

// The browser is where a sign-in happens; nothing waits on it.

/** @param {string} [_email] @param {string} [_serverId] */
export function accountsSignInStart(_email, _serverId) {
  return Promise.reject(new Error("the web signs in on its own page"));
}

export function accountsSignInPending() {
  return Promise.resolve(null);
}

/** @param {string} _code */
export function accountsSignInFinish(_code) {
  return Promise.reject(new Error("the web signs in on its own page"));
}

export function accountsSignInCancel() {
  return Promise.resolve(null);
}

/**
 * @param {(returned: unknown) => void} _callback
 * @returns {() => void} stops listening
 */
export function onAccountsSignInReturned(_callback) {
  return () => {};
}

export function accountsSignOut() {
  return send("DELETE", "/api/accounts/sign-out");
}

// The web is one browser session: sign in and sign out, no accounts kept
// on the device. The accounts page is never linked.

export const hasDeviceAccounts = false;

export function deviceAccountsList() {
  return Promise.resolve([]);
}

/** @param {string} _id */
export function deviceAccountsSwitch(_id) {
  return Promise.reject(new Error("no accounts are kept on the web"));
}

export function deviceAccountsSwitchNext() {
  return Promise.resolve(null);
}

export function lastVisitedPageGet() {
  return Promise.resolve(null);
}

/** @param {string} _path */
export function lastVisitedPageUpdate(_path) {
  return Promise.resolve(null);
}

export function deviceAccountsDeactivate() {
  return Promise.resolve(null);
}

/** @param {string} _id @param {boolean} _losingChanges */
export function deviceAccountsRemove(_id, _losingChanges) {
  return Promise.reject(new Error("no accounts are kept on the web"));
}

/**
 * The server the pages are on, which on the web is the one they came from,
 * with what it offers.
 * @returns {Promise<{display_name: string, host: string, default: boolean, settings: {accounts_sign_up: boolean, accounts_sign_in_code: boolean, accounts_sign_in_apple: boolean, accounts_sign_in_google: boolean, accounts_sign_in_github: boolean, accounts_purchasing: boolean, support: boolean, forum: boolean, communities: "multiple" | "single", feature_flags: Record<string, {user_ids: string[], community_ids: string[], percent: number, everyone: boolean}>}}>}
 */
export async function serversCurrentGet() {
  const [server, document] = await Promise.all([
    send("GET", "/api/servers/current"),
    send("GET", "/api/servers/current/settings"),
  ]);
  return {
    display_name: server.display_name,
    host: window.location.host,
    default: true,
    settings: document.settings,
  };
}

/**
 * The web's server never changes under its pages.
 * @param {() => void} _callback
 * @returns {() => void} stops listening
 */
export function onServersCurrentChanged(_callback) {
  return () => {};
}

/** @returns {Promise<"none" | "listed_only" | "any">} */
export function multiServerGet() {
  return Promise.resolve("none");
}

/** @param {string} _url */
export function deviceServersCreate(_url) {
  return Promise.reject(new Error("the web is on one server"));
}

/** @param {string} _url */
export function serversGet(_url) {
  return Promise.reject(new Error("the web is on one server"));
}

// A trial user: someone using the app on the web without signing up,
// for a day, see docs/design/accounts-local-and-trial-users.md.

/**
 * Whether "Try it now" would make a trial user: the server has trials
 * on and room for one.
 * @returns {Promise<boolean>}
 */
export async function accountsTrialGet() {
  return (await send("GET", "/api/accounts/trial")).available;
}

/**
 * "Try it now": makes a trial user and signs this browser in as them.
 * A browser already signed in stays as it is.
 */
export function accountsTrialCreate() {
  return send("POST", "/api/accounts/trial");
}

/** What is for sale, plans first, each with the prices it sells at. */
export function accountsProductsList() {
  return send("GET", "/api/accounts/products");
}

/**
 * One product for sale, with its prices.
 * @param {string} id
 */
export function accountsProductsGet(id) {
  return send("GET", `/api/accounts/products/${encodeURIComponent(id)}`);
}

/**
 * A checkout for the price, answering `{checkout, url}`: Stripe's page to pay on.
 * @param {string} priceId
 */
export function accountsCheckoutsCreate(priceId) {
  return send("POST", "/api/accounts/checkouts", { price_id: priceId });
}

/**
 * A checkout, asked of Stripe while it may still change.
 * @param {string} id
 */
export function accountsCheckoutsGet(id) {
  return send("GET", `/api/accounts/checkouts/${encodeURIComponent(id)}`);
}

/** The signed-in person's one-time purchases, newest first. */
export function accountsPurchasesList() {
  return send("GET", "/api/accounts/purchases");
}

/** @param {string} id */
export function accountsPurchasesGet(id) {
  return send("GET", `/api/accounts/purchases/${encodeURIComponent(id)}`);
}

/** The signed-in person's plans, newest first, ended ones too. */
export function accountsSubscriptionsList() {
  return send("GET", "/api/accounts/subscriptions");
}

/** @param {string} id */
export function accountsSubscriptionsGet(id) {
  return send("GET", `/api/accounts/subscriptions/${encodeURIComponent(id)}`);
}

/**
 * A change to a plan, answering the plan as it is now.
 * @param {string} id
 * @param {{action: "switch", price_id: string} | {action: "switch_undo" | "cancel" | "resume"}} change
 */
export function accountsSubscriptionsUpdate(id, change) {
  return send("PUT", `/api/accounts/subscriptions/${encodeURIComponent(id)}`, change);
}

/**
 * Stripe's Customer Portal for the plan's card and invoices, answering `{url}`.
 * @param {string} id
 */
export function accountsSubscriptionsPortalCreate(id) {
  return send("POST", `/api/accounts/subscriptions/${encodeURIComponent(id)}/portal`);
}

// Local users are a device's; the web has trial users instead.

export function localUsersCanCreate() {
  return Promise.resolve(false);
}

export function localUsersCreate() {
  return Promise.reject(new Error("only the app has local users"));
}

export function localUsersMove() {
  return Promise.reject(new Error("only the app has local users"));
}

export function localUsersKeepSeparate() {
  return Promise.reject(new Error("only the app has local users"));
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
  return send("GET", `/api/repositories?community_id=${encodeURIComponent(communityId)}`);
}

/**
 * @typedef {{id: string, community_id: string, user_id: string, name: string, repository_path: string, branch: string, base_branch: string, worktree_path: string, artifacts_directory: string, status: "active" | "merged" | "closed", inserted_at: string, updated_at: string, version: number}} Project
 * @typedef {{community_id: string, name: string, repository_path: string, branch: string, base_branch: string, artifacts_directory: string}} ProjectNew
 */

// Projects are online: the server holds them, see core/src/app/projects.rs.

/**
 * The community's projects, newest first.
 * @param {string} communityId
 * @returns {Promise<Project[]>}
 */
export function projectsList(communityId) {
  return send("GET", `/api/projects?community_id=${encodeURIComponent(communityId)}`);
}

/**
 * @param {string} id
 * @returns {Promise<Project>}
 */
export function projectsGet(id) {
  return send("GET", `/api/projects/${encodeURIComponent(id)}`);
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/code_changes`);
}

/**
 * One of the project's changed files with every line of it, not only
 * its changes.
 * @param {string} projectId
 * @param {string} path
 * @returns {Promise<FileChange>}
 */
export function codeChangesGet(projectId, path) {
  return send(
    "GET",
    `/api/projects/${encodeURIComponent(projectId)}/code_changes/file?${new URLSearchParams({ path })}`,
  );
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/plans`);
}

/**
 * A plan: its plan.md as lines, and its open lines by section.
 * @param {string} projectId
 * @param {string} plan
 * @returns {Promise<Plan>}
 */
export function plansGet(projectId, plan) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/plans/${encodeURIComponent(plan)}`);
}

/**
 * @typedef {{name: string, prompt: string, agent: "claude" | "codex", terminal: "tmux" | "rex"}} PlanNew
 * @typedef {{slug: string, agent: Agent}} PlanCreated
 */

/**
 * A new plan: its folder, from its name, with plan.md and its first
 * sections, and its agent started on the server with the prompt. The
 * server takes it from the apps alone, by their bearer token, so a
 * browser's page is refused.
 * @param {string} projectId
 * @param {PlanNew} plan
 * @returns {Promise<PlanCreated>}
 */
export function plansCreate(projectId, plan) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/plans`, plan);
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
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/plans/${encodeURIComponent(plan)}/editor_windows`, { path });
}

/**
 * A file of a plan, as lines, by its path from the plan's folder.
 * @param {string} projectId
 * @param {string} plan
 * @param {string} path
 * @returns {Promise<PlanFile>}
 */
export function plansFilesGet(projectId, plan, path) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/plans/${encodeURIComponent(plan)}/files/${path.split("/").map(encodeURIComponent).join("/")}`);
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/artifacts`);
}

/**
 * One artifact, by its path from the directory, with its text, or its
 * Markdown as HTML.
 * @param {string} projectId
 * @param {string} path
 * @returns {Promise<Artifact>}
 */
export function artifactsGet(projectId, path) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/artifacts/${path.split("/").map(encodeURIComponent).join("/")}`);
}

/**
 * A link that opens the project's artifacts for some hours: a file's
 * address is its `url`, then the file's path.
 * @param {string} projectId
 * @returns {Promise<ArtifactsLink>}
 */
export function artifactsLinksCreate(projectId) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/artifacts_links`);
}

/**
 * Opens an artifact's address in the system browser.
 * @param {string} url
 * @returns {Promise<void>}
 */
export async function artifactsLinksOpen(url) {
  window.open(url, "_blank", "noopener");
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/reviews`);
}

/**
 * The reviews of the project's plan, newest first, each with its
 * comments, as `reviewsList`.
 * @param {string} projectId
 * @param {string} plan the plan's folder name
 * @returns {Promise<ReviewWithComments[]>}
 */
export function reviewsListInPlan(projectId, plan) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/plans/${encodeURIComponent(plan)}/reviews`);
}

/**
 * One review, with its comments.
 * @param {string} id
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsGet(id) {
  return send("GET", `/api/reviews/${encodeURIComponent(id)}`);
}

/**
 * Sends the draft review to a new agent of the project, which answers
 * each comment. It starts a terminal: the server takes it from the apps alone, by their bearer token,
 * so a browser's page is refused.
 * @param {string} id
 * @param {string} note about the whole review, may be blank
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsSubmit(id, note) {
  return send("POST", `/api/reviews/${encodeURIComponent(id)}/submit`, { note });
}

/**
 * Closes the sent review: resolves each of its comments and stops its
 * agent. It stops a terminal: the server takes it from the apps alone, by
 * their bearer token, so a browser's page is refused.
 * @param {string} id
 * @returns {Promise<ReviewWithComments>}
 */
export function reviewsClose(id) {
  return send("POST", `/api/reviews/${encodeURIComponent(id)}/close`);
}

/** @param {string} id */
const reviewCommentPath = (id) => `/api/reviews_comments/${encodeURIComponent(id)}`;

/**
 * A new comment on a line of the project's code, in the person's draft
 * review, made with their first comment; with `plan`, on a line of a
 * file of that plan, in their draft review of the plan.
 * @param {string} projectId
 * @param {ReviewCommentNew} comment
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsCreate(projectId, comment) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/reviews_comments`, comment);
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/reviews_answers`);
}

/**
 * What the agents of the sent reviews of the project's plan answered,
 * as `reviewsAnswersList`.
 * @param {string} projectId
 * @param {string} plan the plan's folder name
 * @returns {Promise<ReviewAnswers[]>}
 */
export function reviewsAnswersListInPlan(projectId, plan) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/plans/${encodeURIComponent(plan)}/reviews_answers`);
}

/**
 * What a sent review's agent answered.
 * @param {string} reviewId
 * @returns {Promise<ReviewAnswers>}
 */
export function reviewsAnswersGet(reviewId) {
  return send("GET", `/api/reviews/${encodeURIComponent(reviewId)}/answers`);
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
  return send("POST", `/api/reviews/${encodeURIComponent(reviewId)}/messages`, { comment_id: commentId, body, follow_line: followLine });
}

/**
 * A draft comment's new body.
 * @param {string} id
 * @param {string} body
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsUpdate(id, body) {
  return send("PUT", reviewCommentPath(id), { body });
}

/**
 * Deletes a draft comment.
 * @param {string} id
 */
export function reviewsCommentsDelete(id) {
  return send("DELETE", reviewCommentPath(id));
}

/**
 * Marks a sent comment resolved, or not resolved again.
 * @param {string} id
 * @param {boolean} resolved
 * @returns {Promise<ReviewComment>}
 */
export function reviewsCommentsResolve(id, resolved) {
  return send("PUT", `${reviewCommentPath(id)}/resolved`, { resolved });
}

/**
 * A new project and its worktree. The server takes it from the apps
 * alone, by their bearer token, so a browser's page is refused.
 * @param {ProjectNew} project
 * @returns {Promise<Project>}
 */
export function projectsCreate(project) {
  return send("POST", "/api/projects", project);
}

/**
 * Commits every change in the project's worktree, on the server. It
 * takes it from the apps alone, by their bearer token.
 * @param {string} projectId
 * @param {CommitNew} commit
 * @returns {Promise<CommitCreated>}
 */
export function projectsCommitsCreate(projectId, commit) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/commits`, commit);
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
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/git_status`);
}

/**
 * Rebases the project's branch onto its base branch, on the server. It
 * takes it from the apps alone, by their bearer token.
 * @param {string} projectId
 * @returns {Promise<RebaseCreated>}
 */
export function projectsRebasesCreate(projectId) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/rebases`);
}

/**
 * Merges the project into its base branch, a fast-forward, then removes
 * its worktree and branch and stops its agents. It takes it from the
 * apps alone, by their bearer token.
 * @param {string} projectId
 * @returns {Promise<Project>}
 */
export function projectsMerge(projectId) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/merge`);
}

/**
 * Removes the project's worktree, keeping its branch, and stops its
 * agents. It takes it from the apps alone, by their bearer token.
 * @param {string} projectId
 * @returns {Promise<Project>}
 */
export function projectsClose(projectId) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/close`);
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
  return send("GET", "/api/github_cli");
}

/**
 * The pasted link read, and the repository listed in Settings that it
 * belongs to, if one is.
 * @param {string} communityId
 * @param {string} url
 * @returns {Promise<RepositoryMatch>}
 */
export function pullRequestsMatchRepository(communityId, url) {
  return send(
    "GET",
    `/api/pull_requests/repository?community_id=${encodeURIComponent(communityId)}&url=${encodeURIComponent(url)}`,
  );
}

/**
 * Reads the pull request with gh and fetches its head and base branches,
 * on the server. It takes it
 * from the apps alone, by their bearer token.
 * @param {PullRequestFetch} fetch
 * @returns {Promise<PullRequestFetched>}
 */
export function pullRequestsFetch(fetch) {
  return send("POST", "/api/pull_requests/fetch", fetch);
}

/**
 * The stack the pull request is in, bottom to top, or the pull request
 * alone, with the other open ones' branches fetched, on the server. It takes it
 * from the apps alone, by their bearer token.
 * @param {PullRequestFetch} fetch
 * @returns {Promise<PullRequestStack>}
 */
export function pullRequestsFetchStack(fetch) {
  return send("POST", "/api/pull_requests/stack/fetch", fetch);
}

/**
 * A project for each open pull request, in order, or the active one
 * already on its branch. One that can't be made says why, and the rest
 * are still made. It takes it
 * from the apps alone, by their bearer token.
 * @param {PullRequestProjectsNew} projects
 * @returns {Promise<PullRequestProject[]>}
 */
export function pullRequestsCreateProjects(projects) {
  return send("POST", "/api/pull_requests/projects", projects);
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

// Agents are online: the server holds them and runs their terminals,
// see core/src/app/agents.rs.

/**
 * The terminals agents can start in on the server, Rex first when it is
 * installed there.
 * @returns {Promise<("tmux" | "rex")[]>}
 */
export function agentsTerminalsList() {
  return send("GET", "/api/agents/terminals");
}

/**
 * @param {string} id
 * @returns {Promise<Agent>}
 */
export function agentsGet(id) {
  return send("GET", `/api/agents/${encodeURIComponent(id)}`);
}

/**
 * Stops the agent: ends its terminal on the server's machine and deletes
 * it. The server takes it from the apps alone, by their bearer token.
 * @param {string} id
 * @returns {Promise<void>}
 */
export function agentsDelete(id) {
  return send("DELETE", `/api/agents/${encodeURIComponent(id)}`);
}

/**
 * The agent's live status and its messages, read from its transcript
 * on the server's machine.
 * @param {string} agentId
 * @returns {Promise<AgentMessages>}
 */
export function agentsMessagesList(agentId) {
  return send("GET", `/api/agents/${encodeURIComponent(agentId)}/messages`);
}

/**
 * Types the prompt into the agent's terminal on the server's machine.
 * The server takes it from the apps alone, by their bearer token.
 * @param {string} agentId
 * @param {PromptNew} prompt
 * @returns {Promise<void>}
 */
export function agentsPromptsCreate(agentId, prompt) {
  return send("POST", `/api/agents/${encodeURIComponent(agentId)}/prompts`, prompt);
}

/**
 * Saves a file pasted, dropped or attached in a prompt in the project's
 * artifacts directory on the server's machine, and answers its path.
 * @param {string} agentId
 * @param {PromptFileNew} file
 * @returns {Promise<PromptFile>}
 */
export function agentsPromptFilesCreate(agentId, file) {
  return send("POST", `/api/agents/${encodeURIComponent(agentId)}/prompt_files`, file);
}

/**
 * Continue: starts a new terminal for a stopped agent on the server's
 * machine, resuming its session, and answers the agent with the new
 * terminal's ids.
 * @param {string} agentId
 * @returns {Promise<Agent>}
 */
export function agentsTerminalsCreate(agentId) {
  return send("POST", `/api/agents/${encodeURIComponent(agentId)}/terminal`);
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
  return send("GET", "/api/quick_agent");
}

/**
 * Saves the Quick Agent's settings on the server; Restart uses them.
 * @param {QuickAgentSettings} settings
 * @returns {Promise<QuickAgent>}
 */
export function quickAgentUpdate(settings) {
  return send("PUT", "/api/quick_agent", settings);
}

/**
 * The Quick Agent's live status and messages. The server starts it first
 * when it isn't running.
 * @returns {Promise<AgentMessages>}
 */
export function quickAgentMessagesList() {
  return send("GET", "/api/quick_agent/messages");
}

/**
 * Types the prompt into the Quick Agent's terminal. Clear sends `/clear`.
 * @param {PromptNew} prompt
 * @returns {Promise<void>}
 */
export function quickAgentPromptsCreate(prompt) {
  return send("POST", "/api/quick_agent/prompts", prompt);
}

/**
 * Saves a file pasted, dropped or attached in a prompt to the Quick Agent
 * in its files directory on the server, and answers its path.
 * @param {PromptFileNew} file
 * @returns {Promise<PromptFile>}
 */
export function quickAgentPromptFilesCreate(file) {
  return send("POST", "/api/quick_agent/prompt_files", file);
}

/**
 * Restart: ends the Quick Agent's terminal and starts a new one, as a new
 * session, with the settings saved.
 * @returns {Promise<QuickAgent>}
 */
export function quickAgentTerminalsCreate() {
  return send("POST", "/api/quick_agent/terminal");
}

/**
 * Show terminal: brings the Quick Agent's terminal to the front on the
 * server's machine.
 * @returns {Promise<TerminalWindow>}
 */
export function quickAgentTerminalWindowsCreate() {
  return send("POST", "/api/quick_agent/terminal_window");
}

/**
 * Show in terminal: brings the agent's terminal to the front on the
 * server's machine.
 * @param {string} agentId
 * @returns {Promise<TerminalWindow>}
 */
export function agentsTerminalWindowsCreate(agentId) {
  return send("POST", `/api/agents/${encodeURIComponent(agentId)}/terminal_window`);
}

/**
 * The live status of each of the project's agents, looked up on the
 * server's machine.
 * @param {string} projectId
 * @returns {Promise<AgentLiveStatus[]>}
 */
export function agentsStatusesList(projectId) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/agents/statuses`);
}

/**
 * The project's agents, newest first.
 * @param {string} projectId
 * @returns {Promise<Agent[]>}
 */
export function agentsList(projectId) {
  return send("GET", `/api/projects/${encodeURIComponent(projectId)}/agents`);
}

/**
 * A new agent in the project's worktree, its terminal started on the
 * server. The server takes it from the apps alone, by their bearer
 * token, so a browser's page is refused.
 * @param {string} projectId
 * @param {AgentNew} agent
 * @returns {Promise<Agent>}
 */
export function agentsCreate(projectId, agent) {
  return send("POST", `/api/projects/${encodeURIComponent(projectId)}/agents`, agent);
}

/** @param {string} communityId the community whose posts to list */
export function postsList(communityId) {
  return send("GET", `/api/posts?community_id=${encodeURIComponent(communityId)}`);
}

/** @param {string} id */
export function postsGet(id) {
  return send("GET", postPath(id));
}

/**
 * @param {string} body
 * @param {string[]} communityIds the communities the post is in
 */
export function postsCreate(body, communityIds) {
  return send("POST", "/api/posts", { body, community_ids: communityIds });
}

/**
 * @param {string} id
 * @param {string} body
 * @param {string[]} communityIds the communities the post is in, exactly
 */
export function postsUpdate(id, body, communityIds) {
  return send("PUT", postPath(id), { body, community_ids: communityIds });
}

/** @param {string} id */
export function postsDelete(id) {
  return send("DELETE", postPath(id));
}

/**
 * Takes the post out of the community: an admin's, for another's post.
 * @param {string} postId
 * @param {string} communityId
 */
export function postsCommunitiesDelete(postId, communityId) {
  return send("DELETE", `${postPath(postId)}/communities/${encodeURIComponent(communityId)}`);
}

/**
 * The post's reactions in the community, counted and each with who
 * gave it, and which the person may take back.
 * @param {string} postId
 * @param {string} communityId
 */
export function postsReactionsList(postId, communityId) {
  return send("GET", `${postPath(postId)}/reactions?community_id=${encodeURIComponent(communityId)}`);
}

/**
 * Gives a reaction to the post in the community, `{emoji}` or `{file}`.
 * @param {string} postId
 * @param {string} communityId
 * @param {{emoji: string} | {file: string}} reaction
 */
export function postsReactionsCreate(postId, communityId, reaction) {
  return send("POST", `${postPath(postId)}/reactions`, { community_id: communityId, reaction });
}

/**
 * Takes the reaction back.
 * @param {string} postId
 * @param {string} id
 */
export function postsReactionsDelete(postId, id) {
  return send("DELETE", `${postPath(postId)}/reactions/${encodeURIComponent(id)}`);
}

/**
 * The file's reactions in the community, counted and each with who
 * gave it, and which the person may take back.
 * @param {string} fileId
 * @param {string} communityId
 */
export function filesReactionsList(fileId, communityId) {
  return send("GET", `${filePath(fileId)}/reactions?community_id=${encodeURIComponent(communityId)}`);
}

/**
 * Gives a reaction to the file in the community, `{emoji}` or `{file}`.
 * @param {string} fileId
 * @param {string} communityId
 * @param {{emoji: string} | {file: string}} reaction
 */
export function filesReactionsCreate(fileId, communityId, reaction) {
  return send("POST", `${filePath(fileId)}/reactions`, { community_id: communityId, reaction });
}

/**
 * Takes the reaction back.
 * @param {string} fileId
 * @param {string} id
 */
export function filesReactionsDelete(fileId, id) {
  return send("DELETE", `${filePath(fileId)}/reactions/${encodeURIComponent(id)}`);
}

/** @param {string} id */
const commentPath = (id) => `/api/comments/${encodeURIComponent(id)}`;

/**
 * The post's comments written in the community.
 * @param {string} postId
 * @param {string} communityId
 */
export function commentsList(postId, communityId) {
  return send("GET", `${postPath(postId)}/comments?community_id=${encodeURIComponent(communityId)}`);
}

/**
 * Writes a comment on the post, in one of its communities.
 * @param {string} postId
 * @param {string} communityId
 * @param {string} body
 */
export function commentsCreate(postId, communityId, body) {
  return send("POST", `${postPath(postId)}/comments`, { community_id: communityId, body });
}

/**
 * @param {string} id
 * @param {string} body
 */
export function commentsUpdate(id, body) {
  return send("PUT", commentPath(id), { body });
}

/** @param {string} id */
export function commentsDelete(id) {
  return send("DELETE", commentPath(id));
}

/** @param {string} id */
const filePath = (id) => `/api/files/${encodeURIComponent(id)}`;

/**
 * A page of the files the user sees whose names contain `name` in any
 * case, of one of `content_types` (any for none), newest first:
 * `{total, files}`, each file
 * `{file, creator, communities, shown_as, state, error}`.
 * @param {{community_id: string, name?: string, content_types?: string[], offset?: number, limit: number}} filter in the community, at most 500 at once
 */
export function filesList({ community_id, name = "", content_types = [], offset = 0, limit }) {
  const query = new URLSearchParams({
    community_id,
    name,
    content_types: content_types.join(","),
    offset: String(offset),
    limit: String(limit),
  });
  return send("GET", `/api/files?${query}`);
}

/** How long a search waits for a pause in typing: each a request to the server. */
export const searchWaitMs = 200;

/**
 * The files the user sees with any of these checksums, up to 500 at once.
 * @param {string[]} sha256s
 */
export function filesDuplicatesList(sha256s) {
  return send("POST", "/api/files/duplicates", { sha256s });
}

/** @param {string} id */
export function filesGet(id) {
  return send("GET", filePath(id));
}

/** How many files a page creates at once: each waits on its upload. */
export const filesCreateAtOnce = 3;

/**
 * Creates the file the person picked: its bytes go straight to object
 * storage, checked against their SHA-256, then the server writes its
 * row; answers the file.
 * @param {File} file
 * @param {string} name
 * @param {string[]} communityIds the communities the file is in, one at least
 * @param {(fraction: number) => void} [onProgress] from 0 to 1
 * @param {string} [sha256] the file's, when the page already has it
 */
export async function filesCreate(file, name, communityIds, onProgress, sha256) {
  sha256 ??= await sha256Of(file);
  const upload = await send("POST", "/api/files/uploads", { content_type: file.type, size: file.size, sha256 });
  if (!upload.uploaded) await putFile(upload, file, onProgress);
  return send("POST", "/api/files", {
    id: upload.id,
    name,
    content_type: upload.content_type,
    size: file.size,
    sha256,
    community_ids: communityIds,
  });
}


/**
 * @param {string} id
 * @param {string} name
 * @param {string[]} communityIds its communities among the user's, exactly
 */
export function filesUpdate(id, name, communityIds) {
  return send("PUT", filePath(id), { name, community_ids: communityIds });
}

/** @param {string} id */
export function filesDelete(id) {
  return send("DELETE", filePath(id));
}

/**
 * Where a page reads the file's bytes from, for an `<img>` or a frame.
 * @param {string} id
 */
export function filesContentUrl(id) {
  return `${filePath(id)}/content`;
}

/** A browser keeps no copies of its own: null. */
export function filesCacheGet() {
  return Promise.resolve(null);
}

export function filesCacheDelete() {
  return Promise.resolve(null);
}

/** Whether this browser writes images to the clipboard. */
export function filesCopySupported() {
  return Promise.resolve(typeof ClipboardItem !== "undefined" && Boolean(navigator.clipboard?.write));
}

/**
 * Copies the image to the clipboard as a PNG, the one image type
 * browsers write, so an animated GIF is copied as its first frame. The
 * write starts before any await, inside the click, as Safari requires;
 * the bytes come with no cache, since a copy the page's <img> left in
 * the cache lacks the bucket's CORS headers this read needs.
 * @param {string} id
 */
export function filesCopy(id) {
  const png = fetch(`${filePath(id)}/content`, { cache: "no-store" }).then(async (response) => {
    if (!response.ok) throw new Error(t`Could not read the image (${response.status})`);
    return asPng(await response.blob());
  });
  return navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
}

/**
 * @param {Blob} image
 * @returns {Promise<Blob>}
 */
async function asPng(image) {
  if (image.type === "image/png") return image;
  const bitmap = await createImageBitmap(image);
  const canvas = document.createElement("canvas");
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0);
  bitmap.close();
  return new Promise((resolve, reject) =>
    canvas.toBlob((png) => (png ? resolve(png) : reject(new Error(t`Could not copy the image`))), "image/png"),
  );
}

export function filesDownloadSupported() {
  return Promise.resolve(true);
}

/**
 * Has the browser save the file under its name.
 * @param {string} id
 * @returns {Promise<string | null>} where it was saved, when known
 */
export function filesDownload(id) {
  window.location.assign(`${filePath(id)}/content?download=1`);
  return Promise.resolve(null);
}

/**
 * The communities the user sees that pass the filter, by name, each with
 * the user's membership when they are in it: `{total, rows, permitted_ids}`,
 * see docs/design/search.md.
 * @param {{name?: string, membership?: "all" | "mine", offset?: number, limit: number}} filter at most 500 at once
 */
export function communitiesList({ name = "", membership = "all", offset = 0, limit }) {
  const query = new URLSearchParams({ name, membership, offset: String(offset), limit: String(limit) });
  return send("GET", `/api/communities?${query}`);
}

/** @param {string} id */
const communityPath = (id) => `/api/communities/${encodeURIComponent(id)}`;

/** One community, `{row: {community, membership}, permitted_ids}`. @param {string} id */
export function communitiesGet(id) {
  return send("GET", communityPath(id));
}

/**
 * A feed's filter as its route's query: the cursor, the kinds and the limit.
 * @param {{before?: {at: string, id: string} | null, kinds?: string[], limit?: number}} filter
 */
function feedQuery({ before = null, kinds = [], limit } = {}) {
  const query = new URLSearchParams();
  if (limit !== undefined) query.set("limit", String(limit));
  if (kinds.length > 0) query.set("kinds", kinds.join(","));
  if (before) {
    query.set("before_at", before.at);
    query.set("before_id", before.id);
  }
  const text = query.toString();
  return text ? `?${text}` : "";
}

/**
 * A page of the community's feed, newest first: `{rows, viewed_until, next}`.
 * @param {string} communityId
 * @param {{before?: {at: string, id: string} | null, kinds?: string[], limit?: number}} [filter]
 */
export function communitiesFeedGet(communityId, filter = {}) {
  return send("GET", `${communityPath(communityId)}/feed${feedQuery(filter)}`);
}

/**
 * How many of the community's newest items the person has not seen, `{count}`.
 * @param {string} communityId
 */
export function communitiesFeedUnseenCount(communityId) {
  return send("GET", `${communityPath(communityId)}/feed/unseen`);
}

/**
 * A page of the person's own feed, what others did with what they made.
 * @param {{before?: {at: string, id: string} | null, kinds?: string[], limit?: number}} [filter]
 */
export function personalFeedGet(filter = {}) {
  return send("GET", `/api/users/current/feed${feedQuery(filter)}`);
}

/** How many of the newest items of the person's own feed they have not seen, `{count}`. */
export function personalFeedUnseenCount() {
  return send("GET", "/api/users/current/feed/unseen");
}

/**
 * Moves how far the person has seen a feed to the newest item shown.
 * @param {"community" | "personal"} feed
 * @param {string | null} communityId the community of a community's feed
 * @param {string} viewedUntil
 */
export function feedsViewedUpdate(feed, communityId, viewedUntil) {
  const path = feed === "community" ? `${communityPath(communityId ?? "")}/feed/viewed` : "/api/users/current/feed/viewed";
  return send("PUT", path, { viewed_until: viewedUntil });
}

/**
 * A community: its name, who sees it, `public` or `private`, and how
 * others join, `open`, `request` or `invite`.
 * @param {{name: string, visibility: string, join_policy: string}} community
 */
export function communitiesCreate(community) {
  return send("POST", "/api/communities", community);
}

/**
 * Writes the fields given over the community, an admin's: its name, who
 * sees it, `public` or `private`, and how others join, `open`,
 * `request` or `invite`.
 * @param {string} id
 * @param {{name?: string, visibility?: string, join_policy?: string}} fields
 */
export function communitiesUpdate(id, fields) {
  return send("PUT", communityPath(id), fields);
}

/**
 * Writes the community's settings, whole: an admin's.
 * @param {string} id
 * @param {Record<string, unknown>} settings
 */
export function communitiesSettingsUpdate(id, settings) {
  return send("PUT", `${communityPath(id)}/settings`, settings);
}

/** @param {string} id */
export function communitiesDelete(id) {
  return send("DELETE", communityPath(id));
}

/**
 * Invites the email to the community, an admin's; the server mails it
 * the link.
 * @param {string} communityId
 * @param {string} email
 */
export function invitesCreate(communityId, email) {
  return send("POST", `${communityPath(communityId)}/invites`, { email });
}

/** The invites to the person's email, each `{invite, community, created_by}`. */
export function invitesList() {
  return send("GET", "/api/invites");
}

/** @param {string} code a link's */
export function invitesGetByCode(code) {
  return send("GET", `/api/invites/codes/${encodeURIComponent(code)}`);
}

/** Joins the community of the invite a link's code is for. @param {string} code */
export function invitesAcceptByCode(code) {
  return send("POST", `/api/invites/codes/${encodeURIComponent(code)}/accept`);
}

/** Joins the invite's community. @param {string} id */
export function invitesAccept(id) {
  return send("POST", `/api/invites/${encodeURIComponent(id)}/accept`);
}

/** @param {string} id */
export function invitesDecline(id) {
  return send("DELETE", `/api/invites/${encodeURIComponent(id)}`);
}

/** Asks to join the community, one whose join policy is `request`. @param {string} communityId */
export function joinRequestsCreate(communityId) {
  return send("POST", `${communityPath(communityId)}/join-requests`);
}

/** The person's requests waiting. */
export function joinRequestsList() {
  return send("GET", "/api/join-requests");
}

/** @param {string} id one of the person's requests */
export function joinRequestsCancel(id) {
  return send("DELETE", `/api/join-requests/${encodeURIComponent(id)}`);
}

/** The community's requests waiting, each `{request, user}`, an admin's. @param {string} communityId */
export function joinRequestsListOfCommunity(communityId) {
  return send("GET", `${communityPath(communityId)}/join-requests`);
}

/** Its person joins. @param {string} id */
export function joinRequestsApprove(id) {
  return send("POST", `/api/join-requests/${encodeURIComponent(id)}/approve`);
}

/** @param {string} id */
export function joinRequestsDecline(id) {
  return send("POST", `/api/join-requests/${encodeURIComponent(id)}/decline`);
}

/** @param {string} communityId */
export function membershipsCreate(communityId) {
  return send("POST", `${communityPath(communityId)}/membership`);
}

/** @param {string} communityId */
export function membershipsDelete(communityId) {
  return send("DELETE", `${communityPath(communityId)}/membership`);
}

/** A community's members, `{rows, permitted_ids}`. @param {string} communityId */
export function membershipsList(communityId) {
  return send("GET", `${communityPath(communityId)}/memberships`);
}

/**
 * @param {string} id
 * @param {string} role
 */
export function membershipsUpdate(id, role) {
  return send("PUT", `/api/memberships/${encodeURIComponent(id)}`, { role });
}

// The web has nothing to sync: it is the server. The nav shows no sync
// status, and the conflicts page shows none.

export function syncRun() {
  return Promise.resolve(null);
}

export function syncStatus() {
  return Promise.resolve(null);
}

/** @param {boolean} _offline */
export function syncSetOffline(_offline) {
  return Promise.resolve(null);
}

/** Holding nothing, and always online, the web needs no modes. */
export function syncModesList() {
  return Promise.resolve([]);
}

/**
 * Calls back after every update the server sends, `{online: true}`: the
 * web's sync is reading again, see `updates.js`.
 * @param {(outcome: unknown) => void} callback
 * @returns {() => void} stops listening
 */
export function onSynced(callback) {
  return updatesListen(callback);
}

export function conflictsList() {
  return Promise.resolve([]);
}

export function pendingChangesList() {
  return Promise.resolve([]);
}

/** @param {string} _id */
export function conflictsReapply(_id) {
  return Promise.reject(new Error("nothing to reapply on the web"));
}

/** @param {string} _id */
export function conflictsTryAgain(_id) {
  return Promise.reject(new Error("nothing to try again on the web"));
}

/** @param {string} _id */
export function conflictsDelete(_id) {
  return Promise.reject(new Error("nothing to let go on the web"));
}

// The Quick Agent's window is the desktop app's: a browser has none.

export function quickPickerClose() {
  return Promise.resolve();
}

export function quickPickerOpen() {
  return Promise.reject(new Error("the Quick Agent's window is the desktop app's"));
}

export function quickPickerOpenApp() {
  return Promise.reject(new Error("the Quick Agent's window is the desktop app's"));
}

export function quickPickerShortcutGet() {
  return Promise.reject(new Error("the Quick Agent's window is the desktop app's"));
}

/** @param {string} _shortcut */
export function quickPickerShortcutUpdate(_shortcut) {
  return Promise.reject(new Error("the Quick Agent's window is the desktop app's"));
}

/**
 * @param {() => void} _callback
 * @returns {() => void} stops listening
 */
export function onQuickPickerOpened(_callback) {
  return () => {};
}

// The steps marked done or skipped on this page since it opened: the web
// stores no setup guide progress, so they last until the page reloads,
// see docs/design/setup-guide.md.
const setupGuideMarked = { done: new Set(), skipped: new Set() };

/**
 * The setup guide at a moment: whether it opens, its steps in order, and
 * the keys of the required steps not done.
 * @typedef {{key: string, required: boolean, scope: "device" | "account", checked: boolean, status: "pending" | "done" | "skipped"}} SetupGuideStep
 * @typedef {{shown: boolean, steps: SetupGuideStep[], required_pending: string[]}} SetupGuide
 * @param {"app_opened" | "signed_in" | "settings_page" | "required_check"} moment
 * @returns {Promise<SetupGuide>}
 */
export function setupGuideGet(moment) {
  const query = new URLSearchParams({
    moment,
    done: [...setupGuideMarked.done].join(","),
    skipped: [...setupGuideMarked.skipped].join(","),
  });
  return send("GET", `/api/setup-guide?${query}`);
}

/**
 * Marks a step done or skipped.
 * @param {string} key
 * @param {"device" | "account"} _scope
 * @param {"done" | "skipped"} status
 */
export function setupGuideStepsUpdate(key, _scope, status) {
  setupGuideMarked.done.delete(key);
  setupGuideMarked.skipped.delete(key);
  setupGuideMarked[status].add(key);
  return Promise.resolve(null);
}

/** The app's version, such as `0.1.0`: one for every release. */
export function versionGet() {
  return send("GET", "/api/version");
}

/**
 * Opens a public page, `home`, `terms` or `privacy`, in a new tab, in the
 * language the pages show: `/es/terms`, or `/terms` in English.
 * @param {"home" | "terms" | "privacy"} page
 * @param {string} locale
 */
export function publicPagesOpen(page, locale) {
  const path = page === "home" ? "" : `/${page}`;
  window.open(locale === "en" ? path || "/" : `/${locale}${path}`, "_blank", "noopener");
  return Promise.resolve();
}

/** Mails the signed-in person the code that confirms deleting their account. */
export function accountsDeletionsCodeCreate() {
  return send("POST", "/api/accounts/deletions/code");
}

/**
 * What deleting the signed-in person's account would do to their
 * communities: `{needing_an_admin, deleted_with_account}`.
 * @returns {Promise<{needing_an_admin: {id: string, name: string}[], deleted_with_account: {id: string, name: string}[]}>}
 */
export function accountsDeletionsPreview() {
  return send("GET", "/api/accounts/deletions/preview");
}

/**
 * Deletes the signed-in person's account with the mailed code, none for a trial.
 * @param {string | null} code
 */
export function accountsDeletionsCreate(code) {
  return send("POST", "/api/accounts/deletions", { code });
}

/** A browser is never pushed to: no phone. */
export function accountsPushTokensAvailable() {
  return Promise.resolve(false);
}

export function accountsPushTokensUpdate() {
  return Promise.reject(new Error("a browser has no phone to push to"));
}

/** A browser has no notification settings to open. */
export function notificationsSettingsOpen() {
  return Promise.reject(new Error("Only the app can open the notification settings"));
}

/** @param {(path: string) => unknown} _callback */
export function onPushTapped(_callback) {
  return Promise.resolve();
}

/**
 * Turns off the email digest of the person the link in it was for, with
 * no sign-in, see docs/design/notifications.md.
 * @param {string} token the link's
 */
export function accountsUnsubscribesCreate(token) {
  return send("POST", `/api/accounts/unsubscribes?token=${encodeURIComponent(token)}`);
}

/** The store this app sells through: on the web, Stripe. */
export function accountsStoreGet() {
  return Promise.resolve("stripe");
}

/** A phone store's sheet: never on the web. */
export function accountsStoreTransactionsCreate(_priceId) {
  return Promise.reject(new Error(t`On the web, plans and products are bought through Stripe`));
}

export function accountsStoreTransactionsRestore() {
  return Promise.reject(new Error(t`Restoring purchases is in the iPhone app`));
}

export function accountsSubscriptionsManageOpen() {
  return Promise.reject(new Error(t`A plan from a phone's store is managed on the phone`));
}
