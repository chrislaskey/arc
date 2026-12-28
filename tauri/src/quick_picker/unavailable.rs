//! The Quick Agent's window where there is none: every platform but
//! macOS.

use tauri::AppHandle;

use crate::command_error::CommandError;

use super::QuickPickerShortcut;

const UNAVAILABLE: &str = "The Quick Agent's window is not available on this device";

pub fn register(_app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

pub fn close(_app: &AppHandle) {}

pub fn open(_app: &AppHandle) -> Result<(), CommandError> {
    Err(UNAVAILABLE.into())
}

pub fn open_app(_app: &AppHandle) -> Result<(), CommandError> {
    Err(UNAVAILABLE.into())
}

pub fn shortcut_get(_app: &AppHandle) -> Result<QuickPickerShortcut, CommandError> {
    Err(UNAVAILABLE.into())
}

pub fn shortcut_update(
    _app: &AppHandle,
    _shortcut: &str,
) -> Result<QuickPickerShortcut, CommandError> {
    Err(UNAVAILABLE.into())
}
