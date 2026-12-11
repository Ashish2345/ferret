import { invoke } from "@tauri-apps/api/core";

export const api = {
  status: () => invoke("status"),
  suggestPlaces: () => invoke("suggest_places"),
  pickFolder: () => invoke("pick_folder"),
  startScan: (paths = []) => invoke("start_scan", { paths }),
  removeRoot: (path) => invoke("remove_root", { path }),
  search: (query, limit) => invoke("search", { query, limit }),
  details: (id) => invoke("details", { id }),
  open: (path) => invoke("open_path", { path }),
  reveal: (path) => invoke("reveal_path", { path }),
  hideQuick: () => invoke("hide_quick"),
  showMain: (query) => invoke("show_main", { query }),
  showQuick: () => invoke("show_quick"),
  library: () => invoke("library"),
  browse: (kind, opts = {}) => invoke("browse", { kind, group: opts.group ?? null, sort: opts.sort ?? null, sinceDays: opts.sinceDays ?? null, minBytes: opts.minBytes ?? null, limit: opts.limit ?? null }),
  toggleStar: (id) => invoke("toggle_star", { id }),
  starredIds: () => invoke("starred_ids"),
  important: () => invoke("important"),
  cleanup: () => invoke("cleanup"),
  cleanupItems: (group, limit) => invoke("cleanup_items", { group, limit }),
  recycle: (groups) => invoke("recycle", { groups }),
  deepScan: () => invoke("deep_scan"),
  deepClean: (ids) => invoke("deep_clean", { ids }),
  storage: (letter) => invoke("storage", { letter }),
  storageChildren: (path) => invoke("storage_children", { path }),
  suggestions: () => invoke("suggestions"),
  applySuggestion: (id) => invoke("apply_suggestion", { id }),
  undoBatch: (batch) => invoke("undo_batch", { batch }),
  setRule: (id, on) => invoke("set_rule", { id, on }),
  autopilot: () => invoke("autopilot"),
  listDir: (path, hidden = false) => invoke("list_dir", { path, hidden }),
  places: () => invoke("places"),
  transfer: (paths, dest, copy = false) => invoke("transfer", { paths, dest, copy }),
  renamePaths: (paths, names) => invoke("rename_paths", { paths, names }),
  newFolder: (parent, name = null) => invoke("new_folder", { parent, name }),
  recyclePaths: (paths) => invoke("recycle_paths", { paths }),
  compress: (paths) => invoke("compress", { paths }),
  openWith: (path) => invoke("open_with", { path }),
  properties: (path) => invoke("properties", { path }),
  openTerminal: (path) => invoke("open_terminal", { path }),
  integrations: () => invoke("integrations"),
  setIntegration: (name, on) => invoke("set_integration", { name, on }),
  startupFolder: () => invoke("startup_folder"),
  getHotkey: () => invoke("get_hotkey"),
  setHotkey: (keys) => invoke("set_hotkey", { keys }),
  history: () => invoke("history"),
  peekText: (path) => invoke("peek_text", { path }),
  aiSettings: () => invoke("ai_settings"),
  setAiSettings: (o) => invoke("set_ai_settings", { key: o.key ?? null, model: o.model ?? null, enabled: o.enabled ?? null }),
};

// Windows icons and thumbnails, as object URLs, cached per path and size.
// At most 6 are made at once, newest request first: scrolling fast through a grid
// shouldn't make the cards now on screen wait behind every card scrolled past.
const thumbs = new Map();
let thumbWeight = 0;
const weightOf = (size) => (size >= 256 ? 16 : 1); // a big preview costs as much as 16 icons
const waiting = [];
let running = 0;
function pump() {
  while (running < 6 && waiting.length) {
    const job = waiting.pop(); // newest first
    running++;
    invoke("thumbnail", { path: job.path, size: job.size })
      .then(job.ok, job.fail)
      .finally(() => { running--; pump(); });
  }
}
export function thumb(path, size = 64) {
  const key = `${size}|${path}`;
  let p = thumbs.get(key);
  if (!p) {
    p = new Promise((ok, fail) => { waiting.push({ path, size, ok, fail }); pump(); }).then(
      (buf) => URL.createObjectURL(new Blob([buf], { type: "image/png" })),
      () => {
        // Try again next time, unless it was already dropped (and maybe asked for anew).
        if (thumbs.get(key) === p) { thumbs.delete(key); thumbWeight -= weightOf(size); }
        return null;
      },
    );
    thumbs.set(key, p);
    thumbWeight += weightOf(size);
    while (thumbWeight > 1500 && thumbs.size > 1) {
      const oldest = thumbs.keys().next().value;
      thumbs.get(oldest).then((u) => u && URL.revokeObjectURL(u));
      thumbs.delete(oldest);
      thumbWeight -= weightOf(Number(oldest.split("|")[0]));
    }
  }
  return p;
}

const PHOTO = new Set(["jpg", "jpeg", "png", "gif", "webp", "heic", "bmp", "tif", "tiff", "avif", "mp4", "mov", "mkv", "avi", "wmv", "webm"]);
/** Pictures and videos show a photo-like thumbnail; everything else shows its icon. */
export const isPhoto = (ext) => PHOTO.has((ext ?? "").toLowerCase());

/** "C:\Users\you\Documents\Bills" → ["Documents", "Bills"] (home-relative where possible). */
export function crumbs(folder) {
  if (!folder) return [];
  const parts = folder.replace(/\\+$/, "").split("\\").filter(Boolean);
  const users = parts.findIndex((p) => p.toLowerCase() === "users");
  return users >= 0 && parts.length > users + 2 ? parts.slice(users + 2) : parts;
}

export function fmtSize(b) {
  if (b == null) return "";
  if (b < 1024) return `${b} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let v = b / 1024;
  let i = 0;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v < 10 ? v.toFixed(1) : Math.round(v)} ${u[i]}`;
}

export function fmtCount(n) {
  return (n ?? 0).toLocaleString("en-US");
}

const sameDay = (a, b) => a.toDateString() === b.toDateString();

/** Short date for result rows: "10:42", "Yesterday", "Nov 18", "Mar 2024". */
export function fmtDate(ms) {
  if (!ms) return "";
  const d = new Date(ms);
  const now = new Date();
  if (sameDay(d, now)) return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const y = new Date(now);
  y.setDate(now.getDate() - 1);
  if (sameDay(d, y)) return "Yesterday";
  if (d.getFullYear() === now.getFullYear()) return d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  return d.toLocaleDateString("en-US", { month: "short", year: "numeric" });
}

export function fmtLong(ms) {
  if (!ms) return "Unknown";
  return new Date(ms).toLocaleString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function fmtAgo(ms) {
  if (!ms) return "never";
  const s = (Date.now() - ms) / 1000;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  return fmtDate(ms);
}

/** "C:\Users\you\Documents\Bills" → "Documents › Bills" (home-relative, last 2 parts). */
export function shortFolder(folder) {
  if (!folder) return "";
  const parts = folder.replace(/\\+$/, "").split("\\").filter(Boolean);
  const users = parts.findIndex((p) => p.toLowerCase() === "users");
  const rest = users >= 0 && parts.length > users + 2 ? parts.slice(users + 2) : parts;
  if (rest.length === 0) return folder;
  return rest.slice(-2).join(" › ");
}

const KIND_COLOR = {
  pdf: "#C8553D",
  doc: "#2F5FD0", docx: "#2F5FD0", rtf: "#2F5FD0", odt: "#2F5FD0",
  xls: "#2E7D4F", xlsx: "#2E7D4F", csv: "#2E7D4F",
  ppt: "#C46A1E", pptx: "#C46A1E",
  zip: "#8A6A1F", rar: "#8A6A1F", "7z": "#8A6A1F",
  exe: "#5B5BB0", msi: "#5B5BB0",
  jpg: "#7A4FB0", jpeg: "#7A4FB0", png: "#7A4FB0", gif: "#7A4FB0", webp: "#7A4FB0", heic: "#7A4FB0",
  mp4: "#B03A6E", mov: "#B03A6E", mkv: "#B03A6E", avi: "#B03A6E",
  mp3: "#1F7A8C", wav: "#1F7A8C", flac: "#1F7A8C",
};

export const extColor = (ext) => KIND_COLOR[ext] ?? "#6B6862";
export const extBadge = (ext) => (ext ? ext.slice(0, 4).toUpperCase() : "FILE");

/** Remove a chip's words from the query text. */
export function dropChip(query, chip) {
  const i = query.toLowerCase().indexOf(chip.text.toLowerCase());
  if (i < 0) return query;
  return (query.slice(0, i) + query.slice(i + chip.text.length)).replace(/\s+/g, " ").trim();
}
