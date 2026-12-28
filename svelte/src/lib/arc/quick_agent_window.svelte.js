// The Quick Agent's window (../../quick-picker/): whether this app has
// it, the Mac app alone, and the shortcut that opens it there. Shared by
// the header's link, the Menu sheet's and the Quick Agent's settings.
// The app is asked once; a browser and the phone app have no window.
import { isTauri } from "@tauri-apps/api/core";
import { quickPickerShortcutGet } from "../core/index.js";

/** @type {{ value: import("../core/tauri-commands.js").QuickPickerShortcut | null }} */
export const quickAgentWindow = $state({ value: null });

let asked = false;

/** Asks the app whether it has the window, once, and keeps its shortcut. */
export function quickAgentWindowLoad() {
  if (asked || !isTauri()) return;
  asked = true;
  quickPickerShortcutGet().then(
    (shortcut) => (quickAgentWindow.value = shortcut),
    () => (quickAgentWindow.value = null),
  );
}
