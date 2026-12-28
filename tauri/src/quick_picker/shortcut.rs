//! The shortcut that opens the Quick Agent's window: this device's, kept
//! in `quick-picker.json` in the app's data directory, beside the
//! accounts. It is the device's, not an account's: it is registered when
//! the app starts, before anyone signs in. Read as the global shortcut
//! plugin reads one, `control+super+KeyT`, and shown as macOS shows it,
//! `⌃⌘T`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Modifiers, Shortcut};

/// The shortcut a device starts with: ⌃⌘T.
pub const DEFAULT: &str = "control+super+KeyT";
const FILE: &str = "quick-picker.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    shortcut: Option<String>,
}

/// Where the shortcut is kept: the folder the accounts are in, `DATA_DIR`
/// in development, see `device_accounts`.
pub fn file_of(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = match std::env::var_os("DATA_DIR") {
        Some(directory) => PathBuf::from(directory),
        None => app
            .path()
            .app_data_dir()
            .map_err(|error| error.to_string())?,
    };
    Ok(directory.join(FILE))
}

/// The shortcut kept in the file, else the default.
pub fn read(file: &Path) -> Shortcut {
    let kept = std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok())
        .and_then(|kept| kept.shortcut)
        .and_then(|text| parsed(&text).ok());
    match kept {
        Some(shortcut) => shortcut,
        None => parsed(DEFAULT).unwrap_or_else(|_| {
            Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::SUPER),
                tauri_plugin_global_shortcut::Code::KeyT,
            )
        }),
    }
}

/// Keeps the shortcut in the file.
pub fn write(file: &Path, shortcut: &Shortcut) -> Result<(), String> {
    let kept = Kept {
        shortcut: Some(shortcut.into_string()),
    };
    let json = serde_json::to_vec_pretty(&kept).map_err(|error| error.to_string())?;
    if let Some(directory) = file.parent() {
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    std::fs::write(file, json).map_err(|error| error.to_string())
}

/// The shortcut in the text, which needs a modifier besides Shift, so
/// typing never opens the window.
pub fn parsed(text: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = text
        .trim()
        .parse()
        .map_err(|error| format!("{text:?} is not a shortcut: {error}"))?;
    let modifiers = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if !shortcut.mods.intersects(modifiers) {
        return Err("a shortcut needs ⌃, ⌥ or ⌘".to_string());
    }
    Ok(shortcut)
}

/// As macOS shows it: its modifiers in the order ⌃⌥⇧⌘, then its key.
pub fn label(shortcut: &Shortcut) -> String {
    let mut label = String::new();
    for (modifier, symbol) in [
        (Modifiers::CONTROL, "⌃"),
        (Modifiers::ALT, "⌥"),
        (Modifiers::SHIFT, "⇧"),
        (Modifiers::SUPER, "⌘"),
    ] {
        if shortcut.mods.contains(modifier) {
            label.push_str(symbol);
        }
    }
    let key = shortcut.key.to_string();
    let key = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(&key);
    label.push_str(key);
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_picker_shortcut_parsed_and_labelled() {
        let default = parsed(DEFAULT).expect("parsed");
        assert_eq!(label(&default), "⌃⌘T");
        let spaced = parsed("alt+shift+Space").expect("parsed");
        assert_eq!(label(&spaced), "⌥⇧Space");
        assert_eq!(label(&parsed("super+Digit1").expect("parsed")), "⌘1");
        assert!(parsed("shift+KeyA").is_err(), "Shift alone types a capital");
        assert!(parsed("KeyA").is_err());
        assert!(parsed("control+").is_err());
    }

    #[test]
    fn quick_picker_shortcut_kept_in_its_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join(FILE);
        assert_eq!(label(&read(&file)), "⌃⌘T", "the default when none is kept");
        let shortcut = parsed("control+alt+KeyQ").expect("parsed");
        write(&file, &shortcut).expect("written");
        assert_eq!(read(&file), shortcut);
        std::fs::write(&file, "not json").expect("written");
        assert_eq!(label(&read(&file)), "⌃⌘T");
    }
}
