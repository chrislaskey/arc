<!-- The app's header, across the window's top above the gutter (AppNav)
     and the page: in the desktop app Back and Forward beside the window
     controls, which it has no browser's buttons for; the app's own items
     (AppHeaderStart); the current community to switch, for someone
     signed in on a server with more than one community; then on the
     right the sync status (SyncMenu, when SYNC_MENU_ENABLED in
     app_header.js), the person's own feed (FeedsMenu,
     when FEEDS_ENABLED), the app's own items (AppHeaderEnd) and the
     person (AccountMenu). Its empty parts drag the window on the desktop. On small windows Back and Forward are
     the bottom bar's (BottomBar). -->
<script>
  import { t } from "ttag";
  import AccountMenu from "./AccountMenu.svelte";
  import AppHeaderEnd from "./AppHeaderEnd.svelte";
  import AppHeaderStart from "./AppHeaderStart.svelte";
  import CurrentCommunityMenu from "./CurrentCommunityMenu.svelte";
  import FeedsMenu from "./FeedsMenu.svelte";
  import { FEEDS_ENABLED } from "../feeds/feeds_kinds.js";
  import SyncMenu from "./SyncMenu.svelte";
  import { SYNC_MENU_ENABLED } from "./app_header.js";
  import { Button, Icon } from "../components/index.js";
  import {
    goBackInHistory,
    goForwardInHistory,
    navigationHistory,
    trackNavigationHistory,
  } from "./navigation_history.svelte.js";
  import { currentUser } from "../current_user.svelte.js";
  import { currentServerHasSingleCommunity } from "../current_server.svelte.js";


  $effect(() => trackNavigationHistory());
</script>

<header class="app-header" data-tauri-drag-region>
  <div class="page-corner" aria-hidden="true"></div>
  <div class="app-header-history">
    <Button
      variant="ghost"
      size="sm"
      class="btn-square"
      aria-label={t`Back`}
      title={t`Back`}
      disabled={!navigationHistory.canGoBack}
      onclick={goBackInHistory}
    >
      <Icon name="hero-chevron-left" class="size-5" />
    </Button>
    <Button
      variant="ghost"
      size="sm"
      class="btn-square"
      aria-label={t`Forward`}
      title={t`Forward`}
      disabled={!navigationHistory.canGoForward}
      onclick={goForwardInHistory}
    >
      <Icon name="hero-chevron-right" class="size-5" />
    </Button>
  </div>
  <AppHeaderStart />
  {#if currentUser.value && !currentServerHasSingleCommunity()}
    <CurrentCommunityMenu />
  {/if}
  <span class="grow self-stretch" data-tauri-drag-region></span>
  {#if currentUser.value && SYNC_MENU_ENABLED}
    <SyncMenu />
  {/if}
  {#if currentUser.value && FEEDS_ENABLED}
    <FeedsMenu />
  {/if}
  <AppHeaderEnd />
  <AccountMenu />
</header>
