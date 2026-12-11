//! Suggested places for setup: the user's main folders and the PC's drives.

use serde::Serialize;
use std::path::PathBuf;
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};

#[derive(Debug, Serialize)]
pub struct FolderSuggestion {
    pub name: String,
    pub path: String,
    pub note: String,
    pub recommended: bool,
}

#[derive(Debug, Serialize)]
pub struct DriveInfo {
    pub letter: String,
    pub path: String,
    pub label: String,
    /// "Local disk", "USB drive", "Network drive"
    pub kind: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_system: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn folders() -> Vec<FolderSuggestion> {
    let entries: [(&str, Option<PathBuf>, &str, bool); 6] = [
        ("Downloads", dirs::download_dir(), "Where most new files arrive", true),
        ("Desktop", dirs::desktop_dir(), "Recommended", true),
        ("Documents", dirs::document_dir(), "Recommended", true),
        ("Pictures", dirs::picture_dir(), "Includes Screenshots", true),
        ("Videos", dirs::video_dir(), "", false),
        ("Music", dirs::audio_dir(), "", false),
    ];
    entries
        .into_iter()
        .filter_map(|(name, path, note, recommended)| {
            let path = path?;
            if !path.is_dir() {
                return None;
            }
            let in_onedrive = path.to_string_lossy().to_lowercase().contains("onedrive");
            let note = if in_onedrive {
                "In OneDrive · cloud-only files stay in the cloud".to_string()
            } else {
                note.to_string()
            };
            Some(FolderSuggestion { name: name.into(), path: path.to_string_lossy().into_owned(), note, recommended })
        })
        .collect()
}

pub fn drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = format!("{}:", (b'A' + i as u8) as char);
        let root = format!("{letter}\\");
        let root_w = wide(&root);
        let kind = match unsafe { GetDriveTypeW(root_w.as_ptr()) } {
            2 => "USB drive",
            3 => "Local disk",
            4 => "Network drive",
            _ => continue, // CD drives, RAM disks, unknown
        };
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(root_w.as_ptr(), &mut free, &mut total, &mut total_free) } == 0 {
            continue; // e.g. a card reader with no card
        }
        let mut label = [0u16; 261];
        let ok = unsafe {
            GetVolumeInformationW(
                root_w.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        let label = if ok != 0 {
            let end = label.iter().position(|&c| c == 0).unwrap_or(label.len());
            String::from_utf16_lossy(&label[..end])
        } else {
            String::new()
        };
        out.push(DriveInfo {
            is_system: letter == system,
            label: if label.is_empty() { kind.to_string() } else { label },
            letter,
            path: root,
            kind: kind.into(),
            total_bytes: total,
            free_bytes: total_free,
        });
    }
    out
}
