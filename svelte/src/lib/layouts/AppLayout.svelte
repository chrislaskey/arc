<!-- The router's layout, around every page: the header (AppHeader) and
     the navigation (AppNav), which outlive the pages so they never redraw
     as they swap, and the page below the header beside the navigation.
     Above the page, the flash messages (FlashMessages). Someone whose
     plan's payment failed sees that banner above every page;
     a guest's notice is in the account menu instead, see AccountMenu.
     The setup guide's pages fill the window, with no header or
     navigation, see docs/design/setup-guide.md. -->
<script>
  import { APP_NAVIGATION } from "../app_navigation.js";
  import AccountsPaymentFailedBanner from "./AccountsPaymentFailedBanner.svelte";
  import AppHeader from "./AppHeader.svelte";
  import AppNav from "./AppNav.svelte";
  import FlashMessages from "./FlashMessages.svelte";
  import RemountPageOnNavigation from "./RemountPageOnNavigation.svelte";
  import { currentConnectionFollow } from "../current_connection.svelte.js";
  import { onSynced } from "../core/index.js";
  import { t } from "ttag";
  import { flashMessageShow } from "../flash_messages.svelte.js";
  import { currentUser, currentUserForget, currentUserLoad, currentUserReload } from "../current_user.svelte.js";
  import { currentPathname, navigateToUrl } from "../router.js";
  import { accountsIndexUrl, isSetupPath } from "../routes.js";
  import { syncModesLoad } from "../sync_modes.svelte.js";

  let { children } = $props();

  currentConnectionFollow();
  syncModesLoad();

  // Asked again on every page, so a sign-in or a sign-out shows here; a
  // failure keeps the last known user, and the page that needs someone says why.
  $effect(() => {
    currentPathname();
    currentUserLoad().catch(() => {});
  });

  // Asked again after each sync in the app, so roles and entitlements
  // another device or the server changed show at once. A sync that found
  // the account deleted elsewhere has removed it from the device: the
  // device's accounts open, saying so. Here rather than in the sync menu,
  // so it happens whether the header shows that menu or not.
  $effect(() =>
    onSynced((outcome) => {
      const { account_deleted: accountDeleted } = /** @type {{account_deleted?: boolean}} */ (outcome ?? {});
      if (accountDeleted) {
        currentUserForget();
        navigateToUrl(accountsIndexUrl()).then(() =>
          flashMessageShow(t`This account was deleted, and removed from this device.`),
        );
        return;
      }
      if (currentUser.value) currentUserReload().catch(() => {});
    }),
  );
</script>

{#if isSetupPath(currentPathname())}
  <div class="setup-layout">
    <FlashMessages />
    <RemountPageOnNavigation>
      {@render children()}
    </RemountPageOnNavigation>
  </div>
{:else}
  <div class="app-shell" data-app-navigation={APP_NAVIGATION}>
    <AppHeader />
    <AppNav />
    <div class="app-layout">
      {#if currentUser.value?.payment_failed_subscription_id}
        <div class="app-banner">
          <AccountsPaymentFailedBanner subscriptionId={currentUser.value.payment_failed_subscription_id} />
        </div>
      {/if}
      <FlashMessages />
      <RemountPageOnNavigation>
        {@render children()}
      </RemountPageOnNavigation>
    </div>
  </div>
{/if}
