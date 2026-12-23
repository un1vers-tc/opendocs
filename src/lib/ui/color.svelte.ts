/** Main colour of the app, saved on this device only. The values are in colors.css. */
export const COLORS = ["morado", "azul", "verde", "rojo", "rosa", "naranja", "grafito"] as const;
export type Color = (typeof COLORS)[number];

const STORAGE_KEY = "opendocx.color";

let current = $state<Color>("morado");

function apply(color: Color): void {
  document.documentElement.dataset.color = color;
}

/** Call once before mounting the app. */
export function initColor(): void {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    current = COLORS.find((color) => color === saved) ?? "morado";
  } catch {
    // Without storage: the default.
  }
  apply(current);
}

export function getColor(): Color {
  return current;
}

export function setColor(color: Color): void {
  current = color;
  apply(color);
  try {
    localStorage.setItem(STORAGE_KEY, color);
  } catch {
    // Storage may be unavailable; the colour still applies for this session.
  }
}
