import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { COLORS, type Color } from "./color.svelte";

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

const css = ["theme.css", "colors.css"].map((file) => readFileSync(`src/lib/ui/${file}`, "utf8")).join("\n");

/** Reads the `--token: #hex` declarations of the block with exactly this selector. */
function block(selector: string): Record<string, string> {
  const start = css.indexOf(`${selector} {`);
  if (start < 0) throw new Error(`block not found: ${selector}`);
  const out: Record<string, string> = {};
  for (const m of css.slice(start, css.indexOf("\n}", start)).matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})/g)) out[m[1]!] = m[2]!;
  return out;
}

/** Every token of a theme, with those of the chosen colour on top. */
function tokens(theme: "light" | "dark", color: Color): Record<string, string> {
  const base = block(`:root[data-theme="${theme}"]`);
  return color === "morado" ? base : { ...base, ...block(`:root[data-theme="${theme}"][data-color="${color}"]`) };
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
  ["text", "surface-3"],
  ["text-muted", "surface-2"],
  ["primary-text", "surface-3"],
  ["ok", "surface-2"],
  ["warn", "surface-2"],
  ["ok", "ok-bg"],
  ["warn", "warn-bg"],
  ["text", "warn-bg"],
  ["danger", "danger-bg"],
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
  ["primary", "surface-2"],
  ["ok", "surface-2"],
  ["danger", "surface-2"],
];

const themes = (["light", "dark"] as const).flatMap((theme) => COLORS.map((color) => [theme, color] as const));

describe.each(themes)("theme %s, colour %s", (theme, color) => {
  const t = tokens(theme, color);

  it.each(TEXT_PAIRS)("text %s on %s is at least 4.5:1", (fg, bg) => {
    expect(ratio(t[fg]!, t[bg]!)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(UI_PAIRS)("UI %s on %s is at least 3:1", (fg, bg) => {
    expect(ratio(t[fg]!, t[bg]!)).toBeGreaterThanOrEqual(3);
  });
});
