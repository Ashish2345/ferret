<p align="center">
  <img src="docs/banner.png" alt="Ferret: find any file in a few letters" width="100%">
</p>

<h3 align="center">Find any file in a few letters. Then let it tidy the rest.</h3>

<p align="center">
  Ferret is a fast, private file finder and organiser for Windows 11.<br>
  Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> anywhere, type a few letters, press <kbd>Enter</kbd>.
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2011-171717?style=for-the-badge&logo=windows&logoColor=white"></a>
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-171717">
  <img alt="Rust" src="https://img.shields.io/badge/engine-Rust-171717?logo=rust">
  <img alt="Tauri 2" src="https://img.shields.io/badge/app-Tauri%202-171717?logo=tauri">
  <img alt="Svelte 5" src="https://img.shields.io/badge/ui-Svelte%205-171717?logo=svelte">
  <img alt="CI" src="../../actions/workflows/ci.yml/badge.svg">
</p>

---

## Why Ferret

File Explorer search is slow, misses things and gives up on typos. Your Downloads folder
is a mess you stopped looking at years ago. Ferret fixes both:

- **It finds things instantly.** Every file name on your drives is held in memory, so
  results appear while you type. Typos are forgiven (`invoce` still finds your invoices).
- **It knows what you mean.** Type `pdfs from last week`, `photos yesterday` or
  `invoice last month` and Ferret reads the kind and the date out of the words.
- **It keeps things tidy, with your say.** Ferret notices files that are in the wrong
  place and offers to move them in one click. Every move can be undone.
- **It stays on your PC.** Ferret reads names, dates and sizes. It never uploads your
  files, and it works fully offline.

## Features

### Search
| | |
|---|---|
| **Quick search from any app** | A pop-up over whatever you're doing. Pick your own shortcut in Settings. |
| **Instant results** | An in-memory name index answers as you type, even across a million files. |
| **Plain-English filters** | Kinds (`photos`, `pdfs`, `videos`) and dates (`yesterday`, `last month`) right in what you type. |
| **Typo-tolerant** | No exact match? Ferret shows the close ones and says so. |
| **Recent searches** | One click to run them again. |

### Browse and organise
| | |
|---|---|
| **Library** | Images, Videos, Music, Documents, Archives and Installers, wherever they are on disk. |
| **Files** | An Explorer replacement inside Storage: folder tree, folder sizes at a glance, list or grid. |
| **Explorer habits that just work** | Checkboxes, <kbd>Ctrl</kbd>/<kbd>Shift</kbd>-click, drag to move (<kbd>Ctrl</kbd>+drag to copy), <kbd>F2</kbd> rename, <kbd>Del</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd>/<kbd>X</kbd>/<kbd>V</kbd>. |
| **Right-click everywhere** | Open with, Open in Terminal, Copy path / name / quoted path, Compress to zip, Properties. |
| **Quick look** | Press <kbd>Space</kbd> to preview a photo or text file. |
| **Bulk rename** | "Name and number" or "Replace text", with a live preview. |
| **Undo** | Every move, copy and rename Ferret makes can be undone, with one button or <kbd>Ctrl</kbd>+<kbd>Z</kbd>. |

### Keep it tidy
| | |
|---|---|
| **Storage** | What fills each drive, what you actually use, and what's new this week. |
| **Ferret noticed** | Bills in Downloads, WhatsApp media, recordings and screenshots, each with a "Move" button. |
| **Autopilot** | Say "Always do this" once and Ferret files new ones the same way. |
| **AI photo matching** *(optional)* | Sorts loose photos into the folders you already have by what's in them. Off until you add a Claude API key. |
| **Clean up** | Old installers, duplicates, forgotten downloads and old screenshots, plus a deep clean for developer caches. Everything goes to the Recycle Bin, never straight to deletion. |

### Feels like part of Windows
- **Light, Glass and Dark** themes. Glass lets your wallpaper show through.
- **"Open in Ferret"** when you right-click a folder or drive in File Explorer.
- **Starts with Windows** in the tray, so quick search is always ready.
- A small **game** to play while Ferret reads your drives the first time.

## Privacy

Ferret is built so you never have to trust it with your files.

- The index holds **names, dates, sizes and folders only**. It lives at
  `%LOCALAPPDATA%\Ferret\index.db` and you can delete it any time.
- Nothing is sent anywhere. No account, no telemetry.
- **AI photo matching is off by default.** If you turn it on with your own Claude API key,
  Ferret sends 4 small thumbnails per group of photos plus the names of your photo
  folders. Never whole folders, never documents. Each group is asked about once and the
  answer is cached.
- Clean up uses the Recycle Bin, and moves can be undone. Deep clean is the one exception:
  it deletes caches that rebuild themselves (browser and developer caches, old app
  versions), and says so before you confirm.

## Install

1. Download `Ferret_x.y.z_x64-setup.exe` from the [latest release](../../releases/latest).
2. Run it. It installs for your account only, so there's no admin prompt.
   The installer isn't code-signed yet, so Windows may show "Windows protected your PC":
   click **More info**, then **Run anyway**.
3. Pick the folders Ferret should know about, and you can search in under a minute.

Uninstalling removes everything Ferret added to Windows. Tick "Delete the application data"
to remove the index too.

## Keyboard shortcuts

| Keys | Does |
|---|---|
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> | Quick search from anywhere (change it in Settings) |
| <kbd>Ctrl</kbd> + <kbd>F</kbd> | Search inside Ferret |
| <kbd>Space</kbd> | Quick look |
| <kbd>F2</kbd> | Rename (bulk rename when several are picked) |
| <kbd>Del</kbd> | Move to the Recycle Bin |
| <kbd>Ctrl</kbd> + <kbd>Z</kbd> | Undo the last move, copy or rename |
| <kbd>Ctrl</kbd> + <kbd>A</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>I</kbd> | Pick everything / flip what's picked |
| <kbd>Alt</kbd> + <kbd>←</kbd> / <kbd>→</kbd> / <kbd>↑</kbd> | Back, forward, up a folder |
| <kbd>Alt</kbd> + <kbd>Enter</kbd> | Properties |

## Build from source

You need **Windows 10 or 11**, [Rust](https://rustup.rs) (stable), **Node.js 20+** and the
**Microsoft C++ Build Tools** ("Desktop development with C++").

```powershell
git clone <this repo>
cd ferret/apps/window
npm ci
npx tauri dev          # run with hot reload
npx tauri build        # release build + installer in target\release\bundle\nsis
```

Run the engine tests from the repo root:

```powershell
cargo test --workspace
```

## How it's built

```
crates/ferret-store   SQLite index (index.db), migrations, one writer thread, in-memory name index
crates/ferret-index   Fast parallel folder walk (MFT + change journal next)
apps/ferret-cli       `ferret` developer command line: scan, search, shell, stats
apps/window           The app: Tauri 2 shell (Rust) + Svelte 5 screens
  src/                Screens: Home, Search, Library, Storage (Overview | Files), Clean up, Settings
  src-tauri/src/      Commands: search, files, organise, storage, AI matching, Windows switches
  src-tauri/windows/  Installer pictures and uninstall hooks
docs/                 Banner and other repo pictures
```

Design notes live in [`apps/window/DESIGN.md`](apps/window/DESIGN.md): black and white,
one action per screen, colour only from your own files.

## Roadmap

- [x] Instant name search with typo tolerance and plain-English filters
- [x] Library, Storage, Files browser, Clean up, Undo
- [x] Suggestions, Autopilot and optional AI photo matching
- [x] Installer, Explorer menu, start with Windows, themes
- [ ] Read the NTFS MFT and change journal for instant first index and live updates
- [ ] Size words in search (`over 1 gb`)
- [ ] Search inside documents and text in screenshots
- [ ] Tabs and drag-to-select in Files
- [ ] Signed installer and automatic updates

## Contributing

Bug reports and ideas are welcome: open an [issue](../../issues/new/choose).
See [CONTRIBUTING.md](CONTRIBUTING.md) before sending a pull request.

## License

Copyright © 2026 the Ferret authors. All rights reserved. See [LICENSE](LICENSE).
