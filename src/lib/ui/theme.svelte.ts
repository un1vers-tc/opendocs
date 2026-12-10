/** Light / dark theme, saved on this device only. */
export type Theme = "light" | "dark";

const STORAGE_KEY = "opendocx.theme";

function readSaved(): Theme | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
}

function systemTheme(): Theme {
  return typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function apply(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
}

let current = $state<Theme>("light");

/** Call once before mounting the app. Uses the saved choice, else the system setting. */
export function initTheme(): void {
  current = readSaved() ?? systemTheme();
  apply(current);
  // Follow later changes of the system theme until the user picks one here.
  if (typeof matchMedia === "function") {
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      if (readSaved() !== null) return;
      current = systemTheme();
      apply(current);
    });
  }
}

export function getTheme(): Theme {
  return current;
}

export function setTheme(theme: Theme): void {
  current = theme;
  apply(theme);
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // Storage may be unavailable; the theme still applies for this session.
  }
}
