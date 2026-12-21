// The pages' calls into app_core (../../../../core). Inside the Tauri app
// they are the app's commands; in a browser they are the web server's JSON
// API. Both answer with the same data, serialized from the same Rust
// types, so a page never knows which it is on. Add a function to both
// files when app_core gains one.
import { isTauri } from "@tauri-apps/api/core";
import * as httpApi from "./http-api.js";
import * as tauriCommands from "./tauri-commands.js";
import { putFile } from "./uploads.js";

export { FormError } from "./form_error.js";
export { sha256Of as filesSha256 } from "./checksums.js";

const core = isTauri() ? tauriCommands : httpApi;

export const currentUserGet = core.currentUserGet;
export const currentUserUpdate = core.currentUserUpdate;
export const currentCommunityGet = core.currentCommunityGet;
export const featureFlagsCurrentList = core.featureFlagsCurrentList;
export const currentCommunityUpdate = core.currentCommunityUpdate;
export const avatarsUploadsCreate = core.avatarsUploadsCreate;
export const avatarsUpdate = core.avatarsUpdate;
export const accountsSignIn = core.accountsSignIn;
export const accountsCode = core.accountsCode;
export const accountsCodeResend = core.accountsCodeResend;
export const accountsSignInConfirm = core.accountsSignInConfirm;
export const accountsSignInPassword = core.accountsSignInPassword;
export const accountsIdentitiesList = core.accountsIdentitiesList;
export const accountsIdentitiesConnect = core.accountsIdentitiesConnect;
export const accountsIdentitiesDelete = core.accountsIdentitiesDelete;
export const accountsPasswordGet = core.accountsPasswordGet;
export const accountsPasswordUpdate = core.accountsPasswordUpdate;
export const accountsPreferencesGet = core.accountsPreferencesGet;
export const accountsPreferencesUpdate = core.accountsPreferencesUpdate;
export const accountsPushTokensAvailable = core.accountsPushTokensAvailable;
export const accountsPushTokensUpdate = core.accountsPushTokensUpdate;
export const notificationsSettingsOpen = core.notificationsSettingsOpen;
export const onPushTapped = core.onPushTapped;
export const accountsDeletionsCodeCreate = core.accountsDeletionsCodeCreate;
export const accountsDeletionsCreate = core.accountsDeletionsCreate;
export const accountsDeletionsPreview = core.accountsDeletionsPreview;
export const accountsUnsubscribesCreate = core.accountsUnsubscribesCreate;
export const accountsSignInStart = core.accountsSignInStart;
export const accountsSignInPending = core.accountsSignInPending;
export const accountsSignInFinish = core.accountsSignInFinish;
export const accountsSignInCancel = core.accountsSignInCancel;
export const onAccountsSignInReturned = core.onAccountsSignInReturned;
export const accountsSignOut = core.accountsSignOut;
export const hasDeviceAccounts = core.hasDeviceAccounts;
export const deviceAccountsList = core.deviceAccountsList;
export const deviceAccountsSwitch = core.deviceAccountsSwitch;
export const deviceAccountsSwitchNext = core.deviceAccountsSwitchNext;
export const lastVisitedPageGet = core.lastVisitedPageGet;
export const lastVisitedPageUpdate = core.lastVisitedPageUpdate;
export const deviceAccountsDeactivate = core.deviceAccountsDeactivate;
export const deviceAccountsRemove = core.deviceAccountsRemove;
export const multiServerGet = core.multiServerGet;
export const deviceServersCreate = core.deviceServersCreate;
export const serversCurrentGet = core.serversCurrentGet;
export const onServersCurrentChanged = core.onServersCurrentChanged;
export const serversGet = core.serversGet;
export const accountsTrialGet = core.accountsTrialGet;
export const accountsTrialCreate = core.accountsTrialCreate;
export const accountsProductsList = core.accountsProductsList;
export const accountsProductsGet = core.accountsProductsGet;
export const accountsCheckoutsCreate = core.accountsCheckoutsCreate;
export const accountsCheckoutsGet = core.accountsCheckoutsGet;
export const accountsStoreGet = core.accountsStoreGet;
export const accountsStoreTransactionsCreate = core.accountsStoreTransactionsCreate;
export const accountsStoreTransactionsRestore = core.accountsStoreTransactionsRestore;
export const accountsSubscriptionsManageOpen = core.accountsSubscriptionsManageOpen;
export const accountsPurchasesList = core.accountsPurchasesList;
export const accountsPurchasesGet = core.accountsPurchasesGet;
export const accountsSubscriptionsList = core.accountsSubscriptionsList;
export const accountsSubscriptionsGet = core.accountsSubscriptionsGet;
export const accountsSubscriptionsUpdate = core.accountsSubscriptionsUpdate;
export const accountsSubscriptionsPortalCreate = core.accountsSubscriptionsPortalCreate;
export const localUsersCanCreate = core.localUsersCanCreate;
export const localUsersCreate = core.localUsersCreate;
export const localUsersMove = core.localUsersMove;
export const localUsersKeepSeparate = core.localUsersKeepSeparate;
export const repositoriesList = core.repositoriesList;
export const projectsList = core.projectsList;
export const projectsGet = core.projectsGet;
export const codeChangesList = core.codeChangesList;
export const projectsCreate = core.projectsCreate;
export const agentsList = core.agentsList;
export const agentsCreate = core.agentsCreate;
export const agentsTerminalsList = core.agentsTerminalsList;
export const agentsStatusesList = core.agentsStatusesList;
export const agentsGet = core.agentsGet;
export const agentsDelete = core.agentsDelete;
export const agentsMessagesList = core.agentsMessagesList;
export const agentsPromptsCreate = core.agentsPromptsCreate;
export const agentsPromptImagesCreate = core.agentsPromptImagesCreate;
export const agentsTerminalWindowsCreate = core.agentsTerminalWindowsCreate;
export const agentsTerminalsCreate = core.agentsTerminalsCreate;
export const postsList = core.postsList;
export const postsGet = core.postsGet;
export const postsCreate = core.postsCreate;
export const postsUpdate = core.postsUpdate;
export const postsDelete = core.postsDelete;
export const postsCommunitiesDelete = core.postsCommunitiesDelete;
export const communitiesFeedGet = core.communitiesFeedGet;
export const communitiesFeedUnseenCount = core.communitiesFeedUnseenCount;
export const personalFeedGet = core.personalFeedGet;
export const personalFeedUnseenCount = core.personalFeedUnseenCount;
export const feedsViewedUpdate = core.feedsViewedUpdate;
export const postsReactionsList = core.postsReactionsList;
export const postsReactionsCreate = core.postsReactionsCreate;
export const postsReactionsDelete = core.postsReactionsDelete;
export const filesReactionsList = core.filesReactionsList;
export const filesReactionsCreate = core.filesReactionsCreate;
export const filesReactionsDelete = core.filesReactionsDelete;
export const commentsList = core.commentsList;
export const commentsCreate = core.commentsCreate;
export const commentsUpdate = core.commentsUpdate;
export const commentsDelete = core.commentsDelete;
export const filesList = core.filesList;
export const searchWaitMs = core.searchWaitMs;
export const filesDuplicatesList = core.filesDuplicatesList;
export const filesGet = core.filesGet;
export const filesCreate = core.filesCreate;
export const filesCreateAtOnce = core.filesCreateAtOnce;
export const filesUpdate = core.filesUpdate;
export const filesDelete = core.filesDelete;
export const filesContentUrl = core.filesContentUrl;
export const filesCacheGet = core.filesCacheGet;
export const filesCacheDelete = core.filesCacheDelete;
export const filesCopySupported = core.filesCopySupported;
export const filesCopy = core.filesCopy;
export const filesDownloadSupported = core.filesDownloadSupported;
export const filesDownload = core.filesDownload;
export const communitiesList = core.communitiesList;
export const communitiesGet = core.communitiesGet;
export const communitiesCreate = core.communitiesCreate;
export const communitiesUpdate = core.communitiesUpdate;
export const communitiesSettingsUpdate = core.communitiesSettingsUpdate;
export const communitiesDelete = core.communitiesDelete;
export const invitesCreate = core.invitesCreate;
export const invitesList = core.invitesList;
export const invitesGetByCode = core.invitesGetByCode;
export const invitesAcceptByCode = core.invitesAcceptByCode;
export const invitesAccept = core.invitesAccept;
export const invitesDecline = core.invitesDecline;
export const joinRequestsCreate = core.joinRequestsCreate;
export const joinRequestsList = core.joinRequestsList;
export const joinRequestsCancel = core.joinRequestsCancel;
export const joinRequestsListOfCommunity = core.joinRequestsListOfCommunity;
export const joinRequestsApprove = core.joinRequestsApprove;
export const joinRequestsDecline = core.joinRequestsDecline;
export const membershipsCreate = core.membershipsCreate;
export const membershipsDelete = core.membershipsDelete;
export const membershipsList = core.membershipsList;
export const membershipsUpdate = core.membershipsUpdate;
export const syncRun = core.syncRun;
export const syncStatus = core.syncStatus;
export const syncSetOffline = core.syncSetOffline;
export const syncModesList = core.syncModesList;
export const onSynced = core.onSynced;
export const conflictsList = core.conflictsList;
export const conflictsReapply = core.conflictsReapply;
export const conflictsTryAgain = core.conflictsTryAgain;
export const conflictsDelete = core.conflictsDelete;
export const pendingChangesList = core.pendingChangesList;
export const quickPickerFilesList = core.quickPickerFilesList;
export const quickPickerPaste = core.quickPickerPaste;
export const quickPickerClose = core.quickPickerClose;
export const quickPickerOpenApp = core.quickPickerOpenApp;
export const quickPickerAccessibilityRequest = core.quickPickerAccessibilityRequest;
export const onQuickPickerOpened = core.onQuickPickerOpened;
export const publicPagesOpen = core.publicPagesOpen;
export const versionGet = core.versionGet;
export const setupGuideGet = core.setupGuideGet;
export const setupGuideStepsUpdate = core.setupGuideStepsUpdate;

/**
 * Uploads the picture straight to object storage, then makes it the
 * user's picture; answers the user. Throws a FormError for a file the
 * server does not take.
 * @param {File} file
 * @param {(fraction: number) => void} [onProgress] from 0 to 1
 */
export async function avatarsUpload(file, onProgress) {
  const upload = await core.avatarsUploadsCreate(file.type, file.size);
  await putFile(upload, file, onProgress);
  return core.avatarsUpdate(upload.key);
}
