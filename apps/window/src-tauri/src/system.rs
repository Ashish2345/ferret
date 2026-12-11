//! The ways Ferret fits into Windows, each one a switch the user turns on or off:
//! start with Windows (quietly, in the tray), "Open in Ferret" when you right-click a
//! folder in File Explorer, and shortcuts on the desktop and in the Start menu.
//! Everything lives under HKCU or in the user's own folders, so no admin prompt is
//! needed, and the uninstaller removes all of it (see windows/hooks.nsh).

use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
/// Folder, folder background (right-click empty space) and drive menus.
const MENU_KEYS: [(&str, &str); 3] = [
    (r"HKCU\Software\Classes\Directory\shell\Ferret", "%1"),
    (r"HKCU\Software\Classes\Directory\Background\shell\Ferret", "%V"),
    (r"HKCU\Software\Classes\Drive\shell\Ferret", "%1"),
];

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
pub struct Integrations {
    pub autostart: bool,
    pub explorer_menu: bool,
    pub desktop: bool,
    pub start_menu: bool,
}

fn exe() -> CmdResult<String> {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
}

fn reg(args: &[&str]) -> bool {
    Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn desktop_lnk() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join("Ferret.lnk"))
}
fn start_lnk() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs\Ferret.lnk"))
}

fn make_lnk(at: &PathBuf, target: &str) -> CmdResult<()> {
    let q = |s: &str| crate::files::ps_quote(s);
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Description='Find any file in a few letters'; $s.Save()",
        q(&at.to_string_lossy()),
        q(target),
        q(&PathBuf::from(target).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()),
        q(target),
    );
    let ok = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if ok { Ok(()) } else { Err("Couldn't make the shortcut".into()) }
}

pub fn integrations_now() -> Integrations {
    Integrations {
        autostart: reg(&["query", RUN_KEY, "/v", "Ferret"]),
        explorer_menu: reg(&["query", MENU_KEYS[0].0]),
        desktop: desktop_lnk().is_some_and(|p| p.exists()),
        start_menu: start_lnk().is_some_and(|p| p.exists()),
    }
}

pub fn set_integration_now(name: String, on: bool) -> CmdResult<Integrations> {
    let exe = exe()?;
    let ok = match (name.as_str(), on) {
        ("autostart", true) => reg(&["add", RUN_KEY, "/v", "Ferret", "/t", "REG_SZ", "/d", &format!("\"{exe}\" --tray"), "/f"]),
        ("autostart", false) => reg(&["delete", RUN_KEY, "/v", "Ferret", "/f"]),
        ("explorer_menu", true) => MENU_KEYS.iter().all(|(key, arg)| {
            reg(&["add", key, "/v", "MUIVerb", "/t", "REG_SZ", "/d", "Open in Ferret", "/f"])
                && reg(&["add", key, "/v", "Icon", "/t", "REG_SZ", "/d", &format!("\"{exe}\",0"), "/f"])
                && reg(&["add", &format!(r"{key}\command"), "/ve", "/t", "REG_SZ", "/d", &format!("\"{exe}\" --open \"{arg}\""), "/f"])
        }),
        ("explorer_menu", false) => {
            for (key, _) in MENU_KEYS {
                reg(&["delete", key, "/f"]);
            }
            true
        }
        ("desktop" | "start_menu", _) => {
            let at = if name == "desktop" { desktop_lnk() } else { start_lnk() }.ok_or("No folder for the shortcut")?;
            if on {
                make_lnk(&at, &exe)?;
            } else if at.exists() {
                std::fs::remove_file(&at).map_err(|e| e.to_string())?;
            }
            true
        }
        _ => return Err(format!("Unknown switch {name}")),
    };
    if !ok {
        return Err("Windows didn't accept that change".into());
    }
    Ok(integrations_now())
}

#[tauri::command]
pub async fn integrations() -> Integrations {
    integrations_now()
}

#[tauri::command]
pub async fn set_integration(name: String, on: bool) -> CmdResult<Integrations> {
    set_integration_now(name, on)
}

/// Switches that are on keep pointing at this Ferret.exe, even after it moved
/// (installed copy, update, or a dev build). Runs once at start, off the main thread.
pub fn refresh() {
    std::thread::spawn(|| {
        let now = integrations_now();
        for (id, on) in [("autostart", now.autostart), ("explorer_menu", now.explorer_menu)] {
            if on {
                let _ = set_integration_now(id.into(), true);
            }
        }
    });
}

/// `--open <folder>` from the Explorer menu: the folder to show, if any.
pub fn open_arg(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--open")?;
    // A drive root arrives as `"C:\"`, which Windows hands over as `C:"`.
    let p = args.get(i + 1)?.trim_end_matches('"').to_string();
    let p = if p.ends_with(':') { format!("{p}\\") } else { p };
    (!p.is_empty()).then_some(p)
}

static STARTUP_FOLDER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub fn set_startup_folder(p: Option<String>) {
    *STARTUP_FOLDER.lock().unwrap() = p;
}
/// The folder Ferret was started with from Explorer, handed to the window once.
#[tauri::command]
pub fn startup_folder() -> Option<String> {
    STARTUP_FOLDER.lock().unwrap().take()
}
