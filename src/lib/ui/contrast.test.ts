import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** WCAG relative luminance of a `#rrggbb` colour. */
function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

function ratio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

/** Reads the `--token: #hex` declarations of one theme block of theme.css. */
function tokens(theme: "light" | "dark"): Record<string, string> {
  const css = readFileSync("src/lib/ui/theme.css", "utf8");
  const block = new RegExp(`:root\\[data-theme="${theme}"\\]\\s*\\{([^}]*)\\}`).exec(css)?.[1];
  if (!block) throw new Error(`theme block not found: ${theme}`);
  const out: Record<string, string> = {};
  for (const m of block.matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})/g)) out[m[1]!] = m[2]!;
  return out;
}

// [foreground, background] pairs used for text: WCAG 1.4.3 needs 4.5:1.
const TEXT_PAIRS: [string, string][] = [
  ["text", "bg"],
  ["text", "surface"],
  ["text", "surface-2"],
  ["text-muted", "bg"],
  ["text-muted", "surface"],
  ["on-primary", "primary"],
  ["on-primary", "primary-hover"],
  ["primary-text", "bg"],
  ["primary-text", "surface"],
  ["primary-text", "surface-2"],
  ["ok", "bg"],
  ["warn", "bg"],
  ["danger", "bg"],
];

// Boundaries of controls and focus indicators: WCAG 1.4.11 needs 3:1.
const UI_PAIRS: [string, string][] = [
  ["border", "bg"],
  ["border", "surface"],
  ["focus", "bg"],
  ["focus", "surface"],
  ["focus", "surface-2"],
  ["primary-hover", "bg"],
  ["primary", "bg"],
  ["primary", "surface"],
  ["ok", "surface-2"],
  ["danger", "surface-2"],
];

describe.each(["light", "dark"] as const)("theme %s", (theme) => {
  const t = tokens(theme);

  it.each(TEXT_PAIRS)("text %s on %s is at least 4.5:1", (fg, bg) => {
    expect(ratio(t[fg]!, t[bg]!)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(UI_PAIRS)("UI %s on %s is at least 3:1", (fg, bg) => {
    expect(ratio(t[fg]!, t[bg]!)).toBeGreaterThanOrEqual(3);
  });
});
