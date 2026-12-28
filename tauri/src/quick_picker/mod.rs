//! The Quick Agent's window: a keyboard shortcut anywhere on the Mac,
//! by default ⌃⌘T, opens a small window near the top of the screen with
//! the Quick Agent's messages and a box for the next prompt, see
//! `docs/design/quick-agent.md`. The agent runs on the server; the
//! window's page asks it through the app's commands, as every page
//! does. The shortcut is this device's, kept in a file of its own beside
//! the accounts, see `shortcut`. With nobody signed in the window says
//! so and opens the app. macOS only, see `popup`; elsewhere the commands
//! answer that it is not available. Built from the template's image
//! picker, an example (`docs/design/quick-picker.md`).

#[cfg(target_os = "macos")]
mod panel;
#[cfg(target_os = "macos")]
mod placement;
#[cfg(target_os = "macos")]
mod popup;
#[cfg(not(target_os = "macos"))]
#[path = "unavailable.rs"]
mod popup;
#[cfg(target_os = "macos")]
mod shortcut;

use serde::Serialize;
use tauri::AppHandle;

use crate::command_error::CommandError;

pub use popup::register;

/// The shortcut that opens the window, as the settings page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuickPickerShortcut {
    /// As the global shortcut plugin reads it, like `control+super+KeyT`.
    pub shortcut: String,
    /// As macOS shows it, like `⌃⌘T`.
    pub label: String,
    /// Why it could not be registered, as when another app holds it.
    pub error: Option<String>,
}

/// Closes the window.
#[tauri::command]
pub fn quick_picker_close(app: AppHandle) {
    popup::close(&app);
}

/// Opens the window, as the shortcut does: the header's link.
#[tauri::command]
pub fn quick_picker_open(app: AppHandle) -> Result<(), CommandError> {
    popup::open(&app)
}

/// Closes the window and brings the app's window to the front, on its
/// accounts page, where a sign-in starts.
#[tauri::command]
pub fn quick_picker_open_app(app: AppHandle) -> Result<(), CommandError> {
    popup::open_app(&app)
}

/// The shortcut that opens the window on this device.
#[tauri::command]
pub fn quick_picker_shortcut_get(app: AppHandle) -> Result<QuickPickerShortcut, CommandError> {
    popup::shortcut_get(&app)
}

/// Opens the window with another shortcut from now on, on this device:
/// modifiers and a key, like `control+super+KeyT`. The one before is
/// kept when the new one can't be registered.
#[tauri::command]
pub fn quick_picker_shortcut_update(
    app: AppHandle,
    shortcut: String,
) -> Result<QuickPickerShortcut, CommandError> {
    popup::shortcut_update(&app, &shortcut)
}
