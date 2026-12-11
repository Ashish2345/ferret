//! Thin, safe wrappers over the Win32 calls the scanner needs.
//!
//! A folder is read with `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)`:
//! one call returns up to 64 KB of entries, each with name, size, times,
//! attributes and NTFS file ID, so no per-file call is needed.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path};
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FileIdBothDirectoryInfo, GetDriveTypeW, GetFileInformationByHandle,
    GetFileInformationByHandleEx, GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// One entry of a folder listing.
#[derive(Debug, Clone)]
pub struct RawEntry {
    pub name: OsString,
    pub attrs: u32,
    pub size: i64,
    /// FILETIME: 100 ns ticks since 1601.
    pub created: i64,
    pub modified: i64,
    pub file_id: u64,
    /// For reparse points, the reparse tag (Windows puts it in the EA size field).
    pub reparse_tag: u32,
}

/// An open handle, closed on drop.
pub struct Handle(HANDLE);

// A Win32 file handle may be used and closed from any thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// UTF-16, nul-terminated, with the `\\?\` prefix so paths longer than 260 characters work.
pub fn long_path(path: &Path) -> Vec<u16> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    let starts = |p: &str| raw.len() >= p.len() && raw.iter().zip(p.encode_utf16()).all(|(a, b)| *a == b);
    let mut out = Vec::with_capacity(raw.len() + 9);
    if starts(r"\\?\") {
        out.extend_from_slice(&raw);
    } else if starts(r"\\") {
        out.extend(r"\\?\UNC\".encode_utf16());
        out.extend_from_slice(&raw[2..]);
    } else {
        out.extend(r"\\?\".encode_utf16());
        out.extend_from_slice(&raw);
    }
    out.push(0);
    out
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn open_dir(path: &Path) -> io::Result<Handle> {
    let w = long_path(path);
    let h = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(h))
}

/// Read every entry of an open folder into `out` (skipping "." and "..").
/// `buf` is reused between calls to avoid allocating per folder.
pub fn read_dir(h: &Handle, buf: &mut Vec<u64>, out: &mut Vec<RawEntry>) -> io::Result<()> {
    if buf.len() < 8 * 1024 {
        buf.resize(8 * 1024, 0); // 64 KB, 8-byte aligned
    }
    loop {
        let ok = unsafe {
            GetFileInformationByHandleEx(
                h.0,
                FileIdBothDirectoryInfo,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NO_MORE_FILES {
                return Ok(());
            }
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let base = buf.as_ptr().cast::<u8>();
        let mut offset = 0usize;
        loop {
            // SAFETY: Windows filled the buffer with a chain of FILE_ID_BOTH_DIR_INFO
            // records, each 8-byte aligned, linked by NextEntryOffset.
            unsafe {
                let info = base.add(offset).cast::<FILE_ID_BOTH_DIR_INFO>();
                let next = ptr::read_unaligned(ptr::addr_of!((*info).NextEntryOffset));
                let name_bytes = ptr::read_unaligned(ptr::addr_of!((*info).FileNameLength));
                let name_ptr = ptr::addr_of!((*info).FileName).cast::<u16>();
                let name = std::slice::from_raw_parts(name_ptr, (name_bytes / 2) as usize);
                let dot = b'.' as u16;
                if name != [dot] && name != [dot, dot] {
                    out.push(RawEntry {
                        name: OsString::from_wide(name),
                        attrs: ptr::read_unaligned(ptr::addr_of!((*info).FileAttributes)),
                        size: ptr::read_unaligned(ptr::addr_of!((*info).EndOfFile)),
                        created: ptr::read_unaligned(ptr::addr_of!((*info).CreationTime)),
                        modified: ptr::read_unaligned(ptr::addr_of!((*info).LastWriteTime)),
                        file_id: ptr::read_unaligned(ptr::addr_of!((*info).FileId)) as u64,
                        reparse_tag: ptr::read_unaligned(ptr::addr_of!((*info).EaSize)),
                    });
                }
                if next == 0 {
                    break;
                }
                offset += next as usize;
            }
        }
    }
}

/// (volume serial, NTFS file ID) of an open file or folder.
pub fn handle_ids(h: &Handle) -> io::Result<(u32, u64)> {
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    Ok((info.dwVolumeSerialNumber, id))
}

#[derive(Debug, Clone)]
pub struct VolumeInfo {
    pub serial: u32,
    pub label: String,
    pub fs: String,
    /// "C:" for drive letters, `None` for network shares.
    pub letter: Option<String>,
    /// 1 fixed, 2 removable, 3 network.
    pub kind: u8,
}

pub fn volume_info(path: &Path, h: &Handle) -> io::Result<VolumeInfo> {
    let mut label = [0u16; 261];
    let mut fs = [0u16; 261];
    let mut serial = 0u32;
    let mut max_component = 0u32;
    let mut fs_flags = 0u32;
    let ok = unsafe {
        GetVolumeInformationByHandleW(
            h.0,
            label.as_mut_ptr(),
            label.len() as u32,
            &mut serial,
            &mut max_component,
            &mut fs_flags,
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let text = |b: &[u16]| {
        let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        String::from_utf16_lossy(&b[..end])
    };

    let prefix = match path.components().next() {
        Some(Component::Prefix(p)) => Some(p.as_os_str().to_string_lossy().into_owned()),
        _ => None,
    };
    let letter = prefix
        .as_deref()
        .filter(|p| p.len() == 2 && p.ends_with(':'))
        .map(|p| p.to_ascii_uppercase());
    let kind = match &prefix {
        Some(p) => match unsafe { GetDriveTypeW(wide_z(&format!("{p}\\")).as_ptr()) } {
            2 => 2, // DRIVE_REMOVABLE
            4 => 3, // DRIVE_REMOTE
            _ => 1,
        },
        None => 1,
    };
    Ok(VolumeInfo { serial, label: text(&label), fs: text(&fs), letter, kind })
}

/// FILETIME ticks to Unix milliseconds. `None` for unset times.
pub fn filetime_to_ms(ft: i64) -> Option<i64> {
    const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
    if ft <= 0 {
        None
    } else {
        Some((ft - UNIX_EPOCH_TICKS) / 10_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_conversion() {
        assert_eq!(filetime_to_ms(116_444_736_000_000_000), Some(0));
        assert_eq!(filetime_to_ms(116_444_736_000_000_000 + 10_000), Some(1));
        assert_eq!(filetime_to_ms(0), None);
    }

    #[test]
    fn long_path_prefixes() {
        let s = |p: &str| String::from_utf16_lossy(&long_path(Path::new(p))).trim_end_matches('\0').to_string();
        assert_eq!(s(r"C:\Users"), r"\\?\C:\Users");
        assert_eq!(s(r"\\server\share\x"), r"\\?\UNC\server\share\x");
        assert_eq!(s(r"\\?\D:\x"), r"\\?\D:\x");
    }

    #[test]
    fn reads_a_real_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), b"hello").unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let h = open_dir(dir.path()).unwrap();
        let mut buf = Vec::new();
        let mut out = Vec::new();
        read_dir(&h, &mut buf, &mut out).unwrap();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "a.txt");
        assert_eq!(out[0].size, 5);
        assert_ne!(out[0].file_id, 0);
        assert!(out[1].attrs & 0x10 != 0);
        let (serial, id) = handle_ids(&h).unwrap();
        assert_ne!(serial, 0);
        assert_ne!(id, 0);
    }
}
