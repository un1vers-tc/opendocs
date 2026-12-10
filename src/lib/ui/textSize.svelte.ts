/**
 * Text size of the whole app, saved on this device only. It scales the root
 * font size, so every rem-based size follows (WCAG 1.4.4); the user's own
 * system setting still applies underneath.
 */
export const TEXT_SIZES = ["normal", "grande", "muy-grande"] as const;
export type TextSize = (typeof TEXT_SIZES)[number];

const STORAGE_KEY = "opendocx.textSize";

let current = $state<TextSize>("normal");

function apply(size: TextSize): void {
  document.documentElement.dataset.textSize = size;
}

function isTextSize(value: unknown): value is TextSize {
  return (TEXT_SIZES as readonly unknown[]).includes(value);
}

/** Call once before mounting the app. */
export function initTextSize(): void {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(STORAGE_KEY);
  } catch {
    // Storage may be unavailable: keep the default size.
  }
  current = isTextSize(saved) ? saved : "normal";
  apply(current);
}

export function getTextSize(): TextSize {
  return current;
}

export function setTextSize(size: TextSize): void {
  current = size;
  apply(size);
  try {
    localStorage.setItem(STORAGE_KEY, size);
  } catch {
    // The size still applies for this session.
  }
}
