//! Working out a file's kind and flags from its name and attributes.

use ferret_store::{flags, kind};

/// Lower-case extension without the dot. `None` for "README" or ".gitignore".
pub fn extension(name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() || ext.len() > 16 {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}

pub fn kind_for(ext: Option<&str>) -> u8 {
    let Some(ext) = ext else { return kind::OTHER };
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "bmp" | "tif" | "tiff"
        | "avif" | "svg" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "ico" => kind::IMAGE,
        "mp4" | "mov" | "mkv" | "avi" | "wmv" | "webm" | "m4v" | "3gp" | "mts" | "m2ts" => kind::VIDEO,
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma" | "amr" => kind::AUDIO,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "txt" | "rtf"
        | "odt" | "ods" | "odp" | "md" | "epub" | "pages" | "numbers" | "key" => kind::DOCUMENT,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "iso" => kind::ARCHIVE,
        // A .exe is a guess until its folder is known: see `is_installer`.
        "exe" | "msi" | "msix" | "appx" | "msixbundle" | "appxbundle" | "appinstaller" => kind::INSTALLER,
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "java" | "c" | "cpp" | "h" | "cs" | "go"
        | "rb" | "php" | "html" | "css" | "json" | "yaml" | "yml" | "toml" | "sql" | "sh"
        | "ps1" | "bat" | "ipynb" => kind::CODE,
        _ => kind::OTHER,
    }
}

/// A program's own folder: an .exe here runs something (a Python tool's launcher in
/// `env\\Scripts`, a build in `target\\release`, a portable app in `bin`). It is not a
/// setup file anyone forgot, and deleting it breaks the program.
pub fn is_program_dir(path_lc: &str) -> bool {
    const PARTS: &[&str] = &[
        "scripts", "bin", "sbin", "lib", "libs", "site-packages", "dist-packages", "tools", "sdk",
        "sdks", "runtimes", "resources", "release", "debug", "build", "dist", "out", "target",
        "x64", "x86", "win64", "win32", "amd64", "arm64", "node_modules", "packages", "pkg",
        "program files", "program files (x86)", "programdata", "appdata", "windows", "envs",
        ".cargo", ".rustup", ".vscode", ".cursor", "plugins", "extensions", "drivers",
    ];
    path_lc.split('\\').any(|p| {
        PARTS.contains(&p) || p.contains("venv") || p == "env" || p.ends_with("-env") || p.ends_with("_env")
            || p.starts_with("python3") || p.contains("conda")
    })
}

/// Files and folders that say "this folder is a code project or a tool's environment".
pub fn is_project_marker(name_lc: &str, is_dir: bool) -> bool {
    if is_dir {
        return matches!(name_lc, ".git" | ".svn" | ".hg" | ".venv" | "venv" | "node_modules" | ".idea" | "__pycache__");
    }
    matches!(
        name_lc,
        "package.json" | "cargo.toml" | "pyproject.toml" | "setup.py" | "setup.cfg" | "requirements.txt"
            | "pipfile" | "go.mod" | "pom.xml" | "build.gradle" | "build.gradle.kts" | "settings.gradle"
            | "composer.json" | "gemfile" | "wrangler.toml" | "cmakelists.txt" | "makefile" | "pubspec.yaml"
            | "deno.json" | "tsconfig.json" | ".gitignore" | "pyvenv.cfg"
    ) || name_lc.ends_with(".sln")
        || name_lc.ends_with(".csproj")
        || name_lc.ends_with(".vcxproj")
}

/// Folders that belong to the person however much code ends up in them: a stray
/// package.json in Documents mustn't hide all of Documents.
pub fn is_personal_root(path_lc: &str) -> bool {
    let parts: Vec<&str> = path_lc.trim_end_matches('\\').split('\\').collect();
    let last = parts.last().copied().unwrap_or("");
    parts.len() <= 1
        || (parts.len() == 3 && parts[1] == "users")
        || matches!(last, "documents" | "desktop" | "downloads" | "pictures" | "videos" | "music" | "onedrive" | "users")
        || last.starts_with("onedrive -")
}

/// Is this file a setup file a person downloaded, rather than a program's own .exe?
pub fn is_installer(name_lc: &str, ext: Option<&str>, dir_lc: &str) -> bool {
    match ext {
        Some("msi" | "msix" | "appx" | "msixbundle" | "appxbundle" | "appinstaller") => true,
        Some("exe") => {
            ["setup", "install", "installer"].iter().any(|w| name_lc.contains(w)) || !is_program_dir(dir_lc)
        }
        _ => false,
    }
}

// Windows file attribute bits (winnt.h).
pub const ATTR_HIDDEN: u32 = 0x2;
pub const ATTR_SYSTEM: u32 = 0x4;
pub const ATTR_DIRECTORY: u32 = 0x10;
pub const ATTR_REPARSE_POINT: u32 = 0x400;
pub const ATTR_OFFLINE: u32 = 0x1000;
pub const ATTR_RECALL_ON_OPEN: u32 = 0x4_0000;
pub const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

/// OneDrive and other cloud-file placeholders use reparse tags 0x9000?01A.
pub fn is_cloud_tag(tag: u32) -> bool {
    tag & 0xFFFF_0FFF == 0x9000_001A
}

pub fn file_flags(name_lc: &str, attrs: u32, kind: u8) -> u32 {
    let mut f = 0;
    if attrs & ATTR_HIDDEN != 0 {
        f |= flags::HIDDEN;
    }
    if attrs & ATTR_SYSTEM != 0 {
        f |= flags::SYSTEM;
    }
    if attrs & (ATTR_RECALL_ON_DATA_ACCESS | ATTR_RECALL_ON_OPEN | ATTR_OFFLINE) != 0 {
        f |= flags::CLOUD_ONLY;
    }
    if kind == kind::IMAGE
        && (name_lc.starts_with("screenshot")
            || name_lc.starts_with("screen shot")
            || name_lc.starts_with("snip")
            || name_lc.contains("screen capture"))
    {
        f |= flags::SCREENSHOT;
    }
    f
}

/// Folders the scan never enters.
pub const DEFAULT_EXCLUDES: &[&str] = &[
    "appdata",
    "node_modules",
    ".git",
    ".svn",
    ".hg",
    "__pycache__",
    ".venv",
    "$recycle.bin",
    "system volume information",
    "$windows.~bt",
    "$windows.~ws",
    "windowsapps",
    "steamapps",
    // Developer caches: huge, rebuilt by tools, never what people search for.
    ".cargo",
    ".rustup",
    ".gradle",
    ".m2",
    ".nuget",
    ".npm",
    ".pnpm-store",
    ".yarn",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".next",
    ".nuxt",
    ".turbo",
    ".parcel-cache",
    "$sysreset",
];

/// Windows' own folders at the top of a drive. Ferret never cleans these and nobody
/// searches them; Storage still lists them when you browse the drive.
pub const SYSTEM_ROOT_DIRS: &[&str] = &[
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "perflogs",
    "msocache",
    "$winreagent",
    "$getcurrent",
    "$windows.~bt",
    "$windows.~ws",
    "boot",
];

/// Build and cache folders mark themselves with this file (Cargo's `target`, many
/// other tools: https://bford.info/cachedir/). Ferret keeps the folder, skips what's inside.
pub const CACHE_TAG: &str = "cachedir.tag";

/// Should the scan go into this sub-folder?
pub fn skip_dir(name_lc: &str, attrs: u32, reparse_tag: u32, excludes: &[String]) -> bool {
    if excludes.iter().any(|e| e == name_lc) {
        return true;
    }
    // Hidden + system folders are Windows' own ($RECYCLE.BIN, Config.Msi, ...).
    if attrs & ATTR_HIDDEN != 0 && attrs & ATTR_SYSTEM != 0 {
        return true;
    }
    // Junctions and symlinks would make us count things twice or loop; cloud folders are fine.
    if attrs & ATTR_REPARSE_POINT != 0 && !is_cloud_tag(reparse_tag) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert_eq!(extension("Invoice.PDF").as_deref(), Some("pdf"));
        assert_eq!(extension("archive.tar.gz").as_deref(), Some("gz"));
        assert_eq!(extension(".gitignore"), None);
        assert_eq!(extension("README"), None);
        assert_eq!(extension("trailing."), None);
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_for(Some("jpg")), kind::IMAGE);
        assert_eq!(kind_for(Some("docx")), kind::DOCUMENT);
        assert_eq!(kind_for(Some("msi")), kind::INSTALLER);
        assert_eq!(kind_for(Some("xyz")), kind::OTHER);
        assert_eq!(kind_for(None), kind::OTHER);
    }

    #[test]
    fn flags_from_attributes_and_name() {
        assert_eq!(file_flags("screenshot 2026-12-01.png", 0, kind::IMAGE), flags::SCREENSHOT);
        assert_eq!(file_flags("screenshot.pdf", 0, kind::DOCUMENT), 0);
        assert_eq!(file_flags("a.txt", ATTR_RECALL_ON_DATA_ACCESS, kind::DOCUMENT), flags::CLOUD_ONLY);
        assert_eq!(file_flags("a.txt", ATTR_HIDDEN | ATTR_SYSTEM, kind::DOCUMENT), flags::HIDDEN | flags::SYSTEM);
    }

    #[test]
    fn folder_skipping() {
        let ex: Vec<String> = DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect();
        assert!(skip_dir("node_modules", ATTR_DIRECTORY, 0, &ex));
        assert!(skip_dir("config.msi", ATTR_DIRECTORY | ATTR_HIDDEN | ATTR_SYSTEM, 0, &ex));
        assert!(skip_dir("link", ATTR_DIRECTORY | ATTR_REPARSE_POINT, 0xA000_0003, &ex));
        assert!(!skip_dir("onedrive", ATTR_DIRECTORY | ATTR_REPARSE_POINT, 0x9000_601A, &ex));
        assert!(!skip_dir("photos", ATTR_DIRECTORY, 0, &ex));
    }
}

#[cfg(test)]
mod installer_tests {
    use super::*;

    #[test]
    fn only_loose_setup_files_are_installers() {
        assert!(is_installer("chrome.exe", Some("exe"), "c:\\users\\me\\downloads"));
        assert!(is_installer("node-v22.msi", Some("msi"), "c:\\users\\me\\desktop"));
        assert!(!is_installer("httpx.exe", Some("exe"), "e:\\proj\\env\\scripts"));
        assert!(!is_installer("pip.exe", Some("exe"), "c:\\users\\me\\proj\\.venv\\scripts"));
        assert!(!is_installer("ferret.exe", Some("exe"), "e:\\ferret\\target\\release"));
        assert!(!is_installer("rg.exe", Some("exe"), "c:\\tools\\ripgrep\\bin"));
        assert!(is_installer("python-3.12-setup.exe", Some("exe"), "c:\\tools"));
        assert!(!is_installer("notes.txt", Some("txt"), "c:\\users\\me\\downloads"));
    }
}
