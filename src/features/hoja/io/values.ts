/** What a sheet cell holds, written the way the user would type it (Spanish style). */
import { formatDate, type FormatId } from "../format";

/** 1234.5 → "1234,5" (decimal comma, no grouping, up to 15 significant digits). */
export function spanishNumber(value: number): string {
  return String(Number(value.toPrecision(15))).replace(".", ",");
}

/**
 * Text the engine would read as something else — a number, a date or a
 * time, a formula, an error, true/false — gets the usual `'` in front, so it
 * stays text (the cell shows it without the `'`).
 */
const MISREAD = [
  /^\s*[-+−]?\s*€?\s*[\d.,]*\d[\d.,]*\s*(€|%)?\s*$/u,
  /^\s*[-+]?\d+(\.\d+)?e[+-]?\d+\s*$/i,
  /^\s*\d{1,4}\s*[/:-]\s*\d/,
  /^[=+'#]/,
  /^\s*(verdadero|falso|true|false)\s*$/i,
];

export function textCell(text: string): string {
  return MISREAD.some((pattern) => pattern.test(text)) ? `'${text}` : text;
}

/** Largest day number that is still a date (31/12/9999). */
const LAST_DAY = 2_958_465;

/**
 * A number as the user would type it in a cell with that format: a whole
 * date as 31/12/2026, a percentage as 15 %, anything else with a decimal comma.
 */
export function numberCell(value: number, format: FormatId): string {
  if (format === "date" && Number.isInteger(value) && value >= 1 && value <= LAST_DAY) return formatDate(value);
  if (format === "percent") return `${spanishNumber(value * 100)} %`;
  return spanishNumber(value);
}
