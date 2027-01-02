// The app's choices for the framework's header (AppHeader.svelte). A seam
// the app edits, see docs/design/template-and-apps.md.

/** The header shows the sync status (SyncMenu): false for an app with no
 * offline mode, whose server is the source of truth. A sync that finds
 * the account deleted is handled either way, by AppLayout. Off in Arc,
 * which has no offline mode: its server is the source of truth. */
export const SYNC_MENU_ENABLED = false;
