// Appearance preferences, remembered between runs and shared by every Ferret window.
import { getCurrentWindow, Effect } from "@tauri-apps/api/window";

const KEY = "ferret.prefs";
function read() {
  try {
    const p = JSON.parse(localStorage.getItem(KEY)) ?? {};
    // Before themes there was only a glass on/off switch.
    if (!p.theme) p.theme = p.glass ? "glass" : "light";
    return p;
  } catch {
    return {};
  }
}

/** theme: "light" (solid white), "glass" (wallpaper shows through), "dark". */
export const prefs = $state({ theme: "light", mini: false, ...read() });

function save() {
  localStorage.setItem(KEY, JSON.stringify(prefs));
}

export async function applyLook() {
  const root = document.documentElement;
  root.classList.toggle("glass", prefs.theme === "glass");
  root.classList.toggle("dark", prefs.theme === "dark");
  const w = getCurrentWindow();
  try {
    await w.setTheme(prefs.theme === "dark" ? "dark" : "light");
  } catch {}
  try {
    await w.setEffects({ effects: [prefs.theme === "glass" || w.label === "quick" ? Effect.Acrylic : Effect.Mica] });
  } catch {
    // Older Windows builds without acrylic still get the translucent colours.
  }
}

export function setTheme(t) {
  prefs.theme = t;
  save();
  applyLook();
}

export function toggleMini() {
  prefs.mini = !prefs.mini;
  save();
}

// Another Ferret window changed the theme: follow it.
window.addEventListener("storage", (e) => {
  if (e.key !== KEY) return;
  Object.assign(prefs, read());
  applyLook();
});
