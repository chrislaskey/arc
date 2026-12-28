//! Opening and closing the Quick Agent's window on macOS: the shortcut,
//! which the settings page changes, and where the window opens, near the
//! top of the screen the pointer is on, like Spotlight.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::MAIN_WINDOW;
use crate::command_error::CommandError;

use super::QuickPickerShortcut;
use super::{panel, placement, shortcut};

const OPENED_EVENT: &str = "quick-picker-opened";
/// The page the app's window shows when the window opens it.
const ACCOUNTS_PATH: &str = "/accounts";

struct QuickPicker {
    /// The file the shortcut is kept in.
    file: PathBuf,
    state: Mutex<State>,
}

struct State {
    shortcut: Shortcut,
    /// Why the shortcut could not be registered, if it could not.
    error: Option<String>,
}

/// Registers the shortcut kept on this device and creates the window,
/// hidden.
pub fn register(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    app.plugin(tauri_nspanel::init())?;
    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |app, _pressed, event| {
                if event.state() == ShortcutState::Pressed
                    && let Err(error) = toggle(app)
                {
                    log::warn!("could not toggle the Quick Agent's window: {error}");
                }
            })
            .build(),
    )?;
    let file = shortcut::file_of(app)?;
    let kept = shortcut::read(&file);
    let error = app
        .global_shortcut()
        .register(kept)
        .err()
        .map(|error| error.to_string());
    match &error {
        None => log::info!("registered {} for the Quick Agent", shortcut::label(&kept)),
        Some(error) => log::warn!(
            "could not register {} for the Quick Agent: {error}",
            shortcut::label(&kept)
        ),
    }
    app.manage(QuickPicker {
        file,
        state: Mutex::new(State {
            shortcut: kept,
            error,
        }),
    });
    panel::create(app)?;
    Ok(())
}

/// Opens the window, or closes it when it's open. Main thread only.
fn toggle(app: &AppHandle) -> Result<(), String> {
    if panel::is_open(app) {
        close(app);
        Ok(())
    } else {
        show(app)
    }
}

/// Opens the window near the top of the screen the pointer is on and
/// tells its page. Main thread only.
fn show(app: &AppHandle) -> Result<(), String> {
    let screen = placement::pointer_screen(app)?;
    let position = placement::keep_on_screen(placement::position_on_screen(&screen), &screen);
    panel::set_position(app, position)?;
    if let Err(error) = app.emit_to(panel::LABEL, OPENED_EVENT, ()) {
        log::warn!("could not tell the Quick Agent's page it opened: {error}");
    }
    panel::show(app)
}

/// Main thread only.
pub fn open(app: &AppHandle) -> Result<(), CommandError> {
    Ok(show(app)?)
}

/// Main thread only.
pub fn close(app: &AppHandle) {
    panel::hide(app);
}

/// Main thread only.
pub fn open_app(app: &AppHandle) -> Result<(), CommandError> {
    close(app);
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or("the app's window is gone")?;
    let mut url = window.url()?;
    if url.path() != ACCOUNTS_PATH {
        url.set_path(ACCOUNTS_PATH);
        url.set_query(None);
        window.navigate(url)?;
    }
    window.unminimize()?;
    window.show()?;
    Ok(window.set_focus()?)
}

pub fn shortcut_get(app: &AppHandle) -> Result<QuickPickerShortcut, CommandError> {
    Ok(shown(&state(app)))
}

/// Registers the new shortcut in place of the old, and keeps it. When it
/// can't be registered, the old one is registered again.
pub fn shortcut_update(app: &AppHandle, text: &str) -> Result<QuickPickerShortcut, CommandError> {
    let wanted = shortcut::parsed(text)?;
    let quick_picker = app.state::<QuickPicker>();
    let mut state = state(app);
    if state.shortcut == wanted && state.error.is_none() {
        return Ok(shown(&state));
    }
    let shortcuts = app.global_shortcut();
    if state.error.is_none() {
        shortcuts
            .unregister(state.shortcut)
            .map_err(|error| error.to_string())?;
    }
    if let Err(error) = shortcuts.register(wanted) {
        let refused = format!(
            "{} could not be registered: {error}",
            shortcut::label(&wanted)
        );
        state.error = shortcuts
            .register(state.shortcut)
            .err()
            .map(|error| error.to_string());
        return Err(refused.into());
    }
    state.shortcut = wanted;
    state.error = None;
    shortcut::write(&quick_picker.file, &wanted)?;
    Ok(shown(&state))
}

fn shown(state: &State) -> QuickPickerShortcut {
    QuickPickerShortcut {
        shortcut: state.shortcut.into_string(),
        label: shortcut::label(&state.shortcut),
        error: state.error.clone(),
    }
}

fn state(app: &AppHandle) -> MutexGuard<'_, State> {
    app.state::<QuickPicker>()
        .inner()
        .state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}
