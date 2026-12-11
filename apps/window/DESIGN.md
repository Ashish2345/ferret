# Ferret design direction: black and white

Ferret is the product name, and the repo, app and data folder (`%LOCALAPPDATA%\Ferret`) carry it too (it was called Ordela until 2026-12-11). The user approved this look on 2026-12-10 after several rounds of design.

History, so nothing comes back by accident:
- "Highlighter" (indigo, purple, marigold, Bricolage) was rejected as flashy.
- Pine and lime on sage, Inter, with glass: "not liking this".
- Warm ink with an amber accent was "too AI-like". The user asked for black and white or a professional palette, so it is now monochrome in the style of Vercel's Geist.
- Logo: the user's own mark, a ferret head whose body forms an F (`src/Logo.svelte`, a vector redraw). It is black on light and white on dark. The earlier face-in-a-square placeholder is gone.

## Principles

1. **One black action per screen.** `#171717` is used only for the main button (Get started, Clean up, Continue) and the Quick search icon. Everything else is white with hairlines.
2. **Colour comes only from files.** Real Windows icons and thumbnails, plus the green status dot `#16A34A`. The interface itself has no hue.
3. **Grey steps, not tints.** Sidebar `#FAFAFA`; hairlines `#EBEBEB`; hover `#F0F0F0`; active nav `#EBEBEB`; selected `#F2F2F2`.
4. **Readable greys.** Text `#171717`; secondary `#525252`; muted `#666666` (5.7:1). `#8F8F8F` is used only for decoration and counts.
5. **Say what happens.** "Files go to the Recycle Bin, so you can always bring them back." "Takes about a minute."

## Tokens

All tokens are CSS variables in `src/app.css`. `--pine` is kept as the name of the action colour and is now black.

## Type

Geist Variable (`@fontsource-variable/geist`), falling back to Segoe UI Variable.
- Page titles are 26/600 at −0.03em. The welcome heading is 52/300.
- Body text is 13.5–14; labels are 12.
- Every number uses tabular figures.

## Navigation (the user's own structure)

- Home and Recent.
- **Library:** Images, Videos, Music, Documents, Archives, Installers, each with a count.
- **Yours:** Important (starred files), and New collection (marked Soon).
- **Clean up**, with a badge for the space it can free.
- Settings, and a Storage card with each drive at the bottom. Appearance (Solid or Glass) lives in Settings.

## Screens

| Screen | File | Data |
|---|---|---|
| Welcome (split, dark illustration) | `Welcome.svelte` | none |
| Setup | `Setup.svelte` | `suggest_places`, `start_scan` |
| Home | `Home.svelte` | `library`, `cleanup`, `search("")` |
| Library, Recent, Important | `Library.svelte` | `browse`, `important`, `toggle_star` |
| Clean up | `CleanUp.svelte` | `cleanup`, `cleanup_items`, `recycle` |
| Search | `Search.svelte` | `search` |
| Settings | `Places.svelte` | `status`, `remove_root` |
| Quick pop-up | `Quick.svelte` | `search` |

### Clean up rules (`src-tauri/src/library.rs`)

| Group | Rule |
|---|---|
| Duplicates | Same name and size. The newest copy stays. A copy is only moved after a byte-by-byte match. |
| Old installers | Installer files older than 30 days. |
| Forgotten downloads | Files in a Downloads folder not changed for 180 days. |
| Old screenshots | Files with the screenshot flag, older than 90 days. |
| Large old videos | Videos over 1 GB not changed for a year. These are never pre-selected. |

Files always go to the Recycle Bin (`SHFileOperationW` with `FOF_ALLOWUNDO`). Nothing is deleted permanently. Starred files are stored in `important.json` next to the index.
