/**
 * The easy mode of the spreadsheet: plain words instead of cell names and
 * formulas. A cell is called by the title of its column and the first word of
 * its line («Importe de Tornillos»), and a formula says what it does.
 * The actions (add a line, add up…) are in Rust: crates/core/src/sheet.rs.
 */
import { es } from "../../lib/i18n/es";
import { parseCellName, type Cell } from "./address";

const t = es.hoja.easy;
const STORAGE_KEY = "opendocx.hoja.modo";

/** Easy unless the user asked for the Excel way on this device. */
export function savedEasyMode(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== "excel";
  } catch {
    return true;
  }
}

export function saveEasyMode(easy: boolean): void {
  try {
    localStorage.setItem(STORAGE_KEY, easy ? "facil" : "excel");
  } catch {
    // Not remembered: the next sheet opens in easy mode.
  }
}

/** What the cells show, by position ("" outside the sheet). */
export type Shown = (row: number, col: number) => string;
/** What was typed in them. */
export type Typed = (row: number, col: number) => string;

const isWords = (text: string) => /\p{L}/u.test(text);

/** Title of a column: the nearest words above the cell with nothing but words over the list. */
export function columnTitle(typed: Typed, at: Cell): string {
  let title = "";
  for (let row = at.row - 1; row >= 0; row--) {
    const raw = typed(row, at.col).trim();
    if (raw === "") {
      if (title) break;
      continue;
    }
    if (raw.startsWith("=") || !isWords(raw)) title = "";
    else title = raw;
  }
  return title;
}

/** Name of a line: the first words in it, before the cell. */
function lineName(typed: Typed, at: Cell): string {
  for (let col = 0; col < at.col; col++) {
    const raw = typed(at.row, col).trim();
    if (raw && !raw.startsWith("=") && isWords(raw)) return raw;
  }
  return "";
}

/** «Importe de Tornillos», «Concepto, línea 4», «Título de la columna»… */
export function placeName(typed: Typed, at: Cell): string {
  const title = columnTitle(typed, at);
  const line = lineName(typed, at);
  // «Total de Importe», not «Importe de Total».
  if (title && /^(sub)?total/i.test(line)) return t.placeBoth.replace("{column}", line).replace("{line}", title);
  if (title && line) return t.placeBoth.replace("{column}", title).replace("{line}", line);
  if (title) return t.placeColumn.replace("{column}", title).replace("{n}", String(at.row + 1));
  if (line) return t.placeLine.replace("{line}", line);
  return t.place.replace("{n}", String(at.row + 1));
}

const REF = String.raw`\$?[A-Z]{1,3}\$?\d{1,4}`;
const ONE_RANGE = new RegExp(String.raw`^=(SUMA|PROMEDIO|MAX|MIN|CONTAR)\((${REF}):(${REF})\)$`);
const TIMES = new RegExp(String.raw`^=(?:SI\(${REF}="";"";)?(${REF})[*×](${REF})\)?$`);

const cellAt = (ref: string) => parseCellName(ref.replaceAll("$", ""));

/** What a formula does, in words. */
export function explainFormula(raw: string, typed: Typed, at: Cell): string {
  const formula = raw.toUpperCase().replace(/\s/g, "");
  const range = ONE_RANGE.exec(formula);
  const first = range && cellAt(range[2]!);
  const last = range && cellAt(range[3]!);
  if (range && first && last) {
    const what = t.functions[range[1] as keyof typeof t.functions];
    if (first.col === last.col) {
      const title = columnTitle(typed, { row: first.row, col: first.col }) || columnTitle(typed, at);
      return title ? what.column.replace("{column}", title) : what.above;
    }
    if (first.row === last.row) return what.line;
    return what.block;
  }
  const product = TIMES.exec(formula);
  const a = product && cellAt(product[1]!);
  const b = product && cellAt(product[2]!);
  if (a && b) {
    const names = [a, b].map((cell) => columnTitle(typed, cell));
    if (names[0] && names[1]) return t.times.replace("{a}", names[0]).replace("{b}", names[1]);
  }
  return t.otherFormula;
}

/** A sheet ready to fill in. */
export interface Starter {
  title: string;
  cells: Record<string, string>;
  formats: Record<string, string>;
}

const EMPTY_LINES = 6;

/** The sheets offered when a new one is empty: titles, empty lines and the total. */
export function starters(): Record<"expenses" | "materials" | "hours", Starter> {
  const total = 2 + EMPTY_LINES;
  const lines = Array.from({ length: EMPTY_LINES }, (_, i) => i + 2);
  const s = t.starters;
  const list = (titles: readonly string[], amountOf: ((row: number) => string) | null, formats: string[]) => {
    const cells: Record<string, string> = {};
    const kinds: Record<string, string> = {};
    const letter = (col: number) => String.fromCharCode(65 + col);
    titles.forEach((title, col) => (cells[`${letter(col)}1`] = title));
    const amount = letter(titles.length - 1);
    for (const row of lines) {
      if (amountOf) cells[`${amount}${row}`] = amountOf(row);
      formats.forEach((format, col) => {
        if (format !== "auto") kinds[`${letter(col)}${row}`] = format;
      });
    }
    cells[`A${total}`] = s.total;
    cells[`${amount}${total}`] = `=SUMA(${amount}2:${amount}${total - 1})`;
    kinds[`${amount}${total}`] = "currency";
    return { cells, formats: kinds };
  };
  return {
    expenses: { title: s.expenses.name, ...list(s.expenses.titles, null, ["auto", "currency"]) },
    materials: {
      title: s.materials.name,
      ...list(s.materials.titles, (r) => `=SI(B${r}="";"";B${r}*C${r})`, ["auto", "auto", "currency", "currency"]),
    },
    hours: {
      title: s.hours.name,
      ...list(s.hours.titles, (r) => `=SI(C${r}="";"";C${r}*D${r})`, ["date", "auto", "auto", "currency", "currency"]),
    },
  };
}

/**
 * Where to go after filling a cell: the next one to the right that is not
 * calculated, or the start of the next line. `null`: the list ends there.
 */
export function nextToFill(typed: Typed, at: Cell, cols: number): Cell | null {
  let titleRow = at.row;
  while (titleRow > 0 && typed(titleRow - 1, at.col).trim() !== "") titleRow--;
  let last = 0;
  let first = -1;
  for (let col = 0; col < cols; col++) {
    if (typed(titleRow, col).trim() === "") continue;
    if (first < 0) first = col;
    last = col;
  }
  for (let col = at.col + 1; col <= last; col++) {
    if (!typed(at.row, col).startsWith("=")) return { row: at.row, col };
  }
  const next = at.row + 1;
  for (let col = Math.max(first, 0); col <= last; col++) {
    // The line of the total: there is no more list.
    if (/^=(SUMA|PROMEDIO)\(/i.test(typed(next, col))) return null;
  }
  return { row: next, col: Math.max(first, 0) };
}
