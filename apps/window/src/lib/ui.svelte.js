// App-wide bits every page can use: the right-click menu, toasts with an action
// (Undo), and asking Main to open a folder in Storage → Files.
import { api } from "./api.js";

export const ui = $state({ menu: null, toast: null, browse: null, hotkey: "Alt+Shift+Space" });
// The quick-search keys, as the user picked them (Settings → Quick search).
api.getHotkey().then((k) => (ui.hotkey = k), () => {});
let timer;

/** items: [{ label, run, kbd?, danger?, disabled? } | "-"] */
export function openMenu(e, items) {
  e.preventDefault();
  e.stopPropagation();
  ui.menu = { x: e.clientX, y: e.clientY, items: items.filter(Boolean) };
}
export const closeMenu = () => (ui.menu = null);

export function toast(text, action = null, ms = 5000) {
  ui.toast = { text, action, id: Date.now() };
  clearTimeout(timer);
  timer = setTimeout(() => (ui.toast = null), action ? Math.max(ms, 7000) : ms);
}

/** A toast with Undo for a batch the backend logged. */
export function undoable(text, batch, after) {
  toast(text, batch ? { label: "Undo", run: async () => { const n = await api.undoBatch(batch); toast(`Put ${n} back`); after?.(); } } : null);
}

export const browseTo = (path) => (ui.browse = { path, at: Date.now() });

const RECENT = "ferret.recentSearches";
export function recentSearches() {
  try { return JSON.parse(localStorage.getItem(RECENT) || "[]"); } catch { return []; }
}
export function rememberSearch(q) {
  q = q.trim();
  if (q.length < 2) return;
  const list = [q, ...recentSearches().filter((x) => x.toLowerCase() !== q.toLowerCase())].slice(0, 8);
  localStorage.setItem(RECENT, JSON.stringify(list));
}

/** The menu for one or more files or folders. `ctx` can add rename / refresh hooks. */
export function fileMenu(paths, ctx = {}) {
  const one = paths.length === 1 ? paths[0] : null;
  const isDir = ctx.isDir ?? false;
  const run = (f) => async () => { try { await f(); } catch (e) { toast(String(e)); } };
  const parent = (p) => p.replace(/\\[^\\]+$/, "");
  const leaf = (p) => p.split("\\").pop();
  const copy = (text, what) => run(async () => { await navigator.clipboard.writeText(text); toast(`${what} copied`); });
  return [
    ...(ctx.extra ?? []),
    ctx.extra?.length && "-",
    one && { label: isDir ? "Open" : "Open", kbd: "Enter", run: run(() => (isDir && ctx.enter ? ctx.enter(one) : api.open(one))) },
    one && !isDir && { label: "Open with…", run: run(() => api.openWith(one)) },
    one && !ctx.inFolders && { label: "Show in Ferret", run: () => browseTo(isDir ? one : parent(one)) },
    one && { label: "Show in File Explorer", run: run(() => api.reveal(one)) },
    one && { label: "Open in Terminal", run: run(() => api.openTerminal(isDir ? one : parent(one))) },
    "-",
    { label: paths.length > 1 ? `Copy ${paths.length} paths` : "Copy path", kbd: "Ctrl Shift C", run: copy(paths.join("\n"), paths.length > 1 ? "Paths" : "Path") },
    { label: paths.length > 1 ? "Copy names" : "Copy name", run: copy(paths.map(leaf).join("\n"), paths.length > 1 ? "Names" : "Name") },
    { label: "Copy as \"path\"", run: copy(paths.map((p) => `"${p}"`).join(" "), "Quoted path") },
    one && !isDir && { label: "Copy folder path", run: copy(parent(one), "Folder path") },
    "-",
    ctx.rename && { label: paths.length > 1 ? `Rename ${paths.length} items…` : "Rename", kbd: "F2", run: () => ctx.rename(paths) },
    { label: "Move to…", run: run(async () => { const d = await api.pickFolder(); if (!d) return; const r = await api.transfer(paths, d, false); undoable(`Moved ${r.done} to ${d.split("\\").pop()}${r.error ? ` · ${r.error}` : ""}`, r.batch, ctx.changed); ctx.changed?.(); }) },
    { label: "Copy to…", run: run(async () => { const d = await api.pickFolder(); if (!d) return; const r = await api.transfer(paths, d, true); undoable(`Copied ${r.done} to ${d.split("\\").pop()}`, r.batch, ctx.changed); ctx.changed?.(); }) },
    { label: "Compress to zip", run: run(async () => { toast("Zipping…"); const z = await api.compress(paths); toast(`Made ${z.split("\\").pop()}`); ctx.changed?.(); }) },
    one && { label: "Properties", run: run(() => api.properties(one)) },
    "-",
    { label: "Move to Recycle Bin", kbd: "Del", danger: true, run: run(async () => { const n = await api.recyclePaths(paths); toast(n ? `${n} moved to the Recycle Bin. Restore from there if you need them.` : "Already gone from the disk, so it's off the list now."); ctx.changed?.(); }) },
  ];
}
