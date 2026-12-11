// Which sections are folded away (sidebar groups, Home sections). Remembered between runs.
const KEY = "ferret.folded";

function load() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

export const folded = $state(load());

export function toggleFold(key) {
  folded[key] = !folded[key];
  localStorage.setItem(KEY, JSON.stringify(folded));
}
