//! The quick-search shortcut. Users pick it in Settings; it is saved next to the index
//! as hotkey.txt. Ctrl+Alt+Space used to be the default but Claude uses it, so the
//! default is Alt+Shift+Space.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Mutex;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub const DEFAULT: &str = "Alt+Shift+Space";

/// The tray's "Quick search" item, so its label can show the current keys.
pub struct TrayItem(pub MenuItem<Wry>);

static CURRENT: Mutex<Option<(String, Shortcut)>> = Mutex::new(None);

fn file() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Ferret").join("hotkey.txt")
}

fn parse(keys: &str) -> Result<Shortcut, String> {
    Shortcut::from_str(keys.trim()).map_err(|_| format!("Ferret can't use {keys} as a shortcut"))
}

/// The saved keys (or the default) and the shortcut to register at start.
pub fn load() -> (String, Shortcut) {
    let saved = std::fs::read_to_string(file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let keys = saved.unwrap_or_else(|| DEFAULT.to_string());
    let sc = parse(&keys).unwrap_or_else(|_| parse(DEFAULT).expect("default shortcut"));
    *CURRENT.lock().unwrap() = Some((keys.clone(), sc));
    (keys, sc)
}

pub fn is_current(sc: &Shortcut) -> bool {
    CURRENT.lock().unwrap().as_ref().is_some_and(|(_, c)| c == sc)
}

pub fn tray_label(keys: &str) -> String {
    format!("Quick search\t{keys}")
}

#[tauri::command]
pub fn get_hotkey() -> String {
    CURRENT.lock().unwrap().as_ref().map(|(k, _)| k.clone()).unwrap_or_else(|| DEFAULT.to_string())
}

/// Switches to new keys. If Windows or another app already owns them, the old
/// shortcut stays and the error says so.
#[tauri::command]
pub fn set_hotkey(app: AppHandle, keys: String) -> Result<String, String> {
    let new = parse(&keys)?;
    let gs = app.global_shortcut();
    let old = CURRENT.lock().unwrap().clone();
    if let Some((_, o)) = &old {
        if *o == new {
            return Ok(keys);
        }
        let _ = gs.unregister(*o);
    }
    if gs.register(new).is_err() {
        if let Some((_, o)) = &old {
            let _ = gs.register(*o);
        }
        return Err(format!("{keys} is already used by another app. Try a different one."));
    }
    *CURRENT.lock().unwrap() = Some((keys.clone(), new));
    let f = file();
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&f, &keys).map_err(|e| e.to_string())?;
    if let Some(item) = app.try_state::<TrayItem>() {
        let _ = item.0.set_text(tray_label(&keys));
    }
    Ok(keys)
}
