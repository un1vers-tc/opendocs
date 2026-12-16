/**
 * The `.ohoja` file: one sheet of the spreadsheet («Word y Excel»), plain JSON.
 * Saved and opened by the same commands as the editor's `.odoc` documents
 * (src-tauri/src/odoc.rs), which check `format`, `version`, `id` and `title`.
 *
 * ```json
 * {
 *   "format": "opendocx-ohoja",
 *   "version": 1,
 *   "id": "0193…",            letters, digits and hyphens (names the backup folder)
 *   "title": "Gastos de septiembre",
 *   "created_at": "2026-09-01T10:00:00.000Z",
 *   "updated_at": "2026-09-03T18:30:00.000Z",
 *   "rows": 50,               size of the grid shown: 1–1000 rows,
 *   "cols": 10,               1–52 columns (A…AZ)
 *   "cells": { "A1": "Concepto", "B2": "12,50", "B5": "=SUMA(B2:B4)" },
 *   "formats": { "B2": "currency", "B5": "currency" }
 * }
 * ```
 *
 * - `cells`: what the user typed, by address (column letters + row number,
 *   inside `rows` × `cols`); empty cells are absent. Results are never
 *   stored: the engine (engine.ts) computes them when the sheet opens.
 *   - A formula starts with `=` and uses the Spanish function names with `;`
 *     between arguments and `,` as the decimal mark: `=SUMA(B2:B4)`,
 *     `=PROMEDIO(B2;B3)`, `=SI(B2>10;"sí";"no")`, `=B2*1,21`. English names
 *     (`SUM`) are accepted too, and `×` `÷` `−` are read as `*` `/` `-`.
 *   - Anything else is a value written the Spanish way — `1.234,5`,
 *     `12,50 €`, `15 %`, `31/12/2026` — or text. `engineInput()` (engine.ts)
 *     turns it into what the engine reads (it also takes `12.5` as 12,5).
 * - `formats`: how a number is shown (format.ts); absent means `auto`.
 *   `number` 1.234,50 · `currency` 1.234,50 € · `percent` 15,00 % · `date` 31/12/2026.
 */
import { ApiError } from "../../lib/api/errors";
import { cellName, parseCellName } from "./address";
import { FORMAT_IDS, type FormatId } from "./format";

export const OHOJA_FORMAT = "opendocx-ohoja";
export const OHOJA_VERSION = 1;
/** Size of a new sheet. */
export const NEW_ROWS = 50;
export const NEW_COLS = 10;
export const MAX_ROWS = 1000;
/** A…AZ. */
export const MAX_COLS = 52;
/** Largest file the backend saves (`MAX_BYTES` in src-tauri/src/odoc.rs). */
export const MAX_OHOJA_BYTES = 50 * 1024 * 1024;
/** Longest content of one cell (as in Excel). */
export const MAX_CELL_CHARS = 32_767;

export interface OhojaSheet {
  format: typeof OHOJA_FORMAT;
  version: number;
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  rows: number;
  cols: number;
  /** What the user typed, by address ("B3"). */
  cells: Record<string, string>;
  /** Number formats by address; absent = "auto". */
  formats: Record<string, FormatId>;
}

export function newSheet(title: string): OhojaSheet {
  const now = new Date().toISOString();
  return {
    format: OHOJA_FORMAT,
    version: OHOJA_VERSION,
    id: crypto.randomUUID(),
    title,
    created_at: now,
    updated_at: now,
    rows: NEW_ROWS,
    cols: NEW_COLS,
    cells: {},
    formats: {},
  };
}

/** Entries sorted by row, then column, so the file reads top to bottom. */
function byAddress<T>(entries: Iterable<[string, T]>): Record<string, T> {
  const order = (name: string) => {
    const cell = parseCellName(name)!;
    return cell.row * MAX_COLS + cell.col;
  };
  return Object.fromEntries([...entries].sort(([a], [b]) => order(a) - order(b)));
}

/** The file's JSON text (cells in reading order). */
export function serializeSheet(sheet: OhojaSheet): string {
  return JSON.stringify({
    ...sheet,
    cells: byAddress(Object.entries(sheet.cells)),
    formats: byAddress(Object.entries(sheet.formats)),
  });
}

const invalid = () => new ApiError({ code: "odoc_invalid" });

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function text(value: unknown, fallback: string, max: number): string {
  return typeof value === "string" ? value.slice(0, max) : fallback;
}

function size(value: unknown, fallback: number, max: number): number {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 ? Math.min(value, max) : fallback;
}

/** Reads and checks the JSON text of a `.ohoja` file. Throws `ApiError` (odoc_invalid, odoc_too_new). */
export function parseSheet(source: string): OhojaSheet {
  let raw: unknown;
  try {
    raw = JSON.parse(source);
  } catch {
    throw invalid();
  }
  if (!isRecord(raw) || raw.format !== OHOJA_FORMAT) throw invalid();
  if (typeof raw.version !== "number" || !Number.isInteger(raw.version) || raw.version < 1) {
    throw invalid();
  }
  if (raw.version > OHOJA_VERSION) throw new ApiError({ code: "odoc_too_new" });
  if (typeof raw.id !== "string" || !/^[A-Za-z0-9-]{1,64}$/.test(raw.id)) throw invalid();
  const rawCells = raw.cells ?? {};
  const rawFormats = raw.formats ?? {};
  if (!isRecord(rawCells) || !isRecord(rawFormats)) throw invalid();

  let rows = size(raw.rows, NEW_ROWS, MAX_ROWS);
  let cols = size(raw.cols, NEW_COLS, MAX_COLS);
  const cells: Record<string, string> = {};
  const formats: Record<string, FormatId> = {};
  for (const [address, value] of Object.entries(rawCells)) {
    const cell = parseCellName(address);
    if (!cell || cell.row >= MAX_ROWS || cell.col >= MAX_COLS || typeof value !== "string") throw invalid();
    if (value === "") continue;
    // The grid always shows every cell that has something.
    rows = Math.max(rows, cell.row + 1);
    cols = Math.max(cols, cell.col + 1);
    cells[cellName(cell.row, cell.col)] = value.slice(0, MAX_CELL_CHARS);
  }
  for (const [address, value] of Object.entries(rawFormats)) {
    const cell = parseCellName(address);
    if (!cell || cell.row >= MAX_ROWS || cell.col >= MAX_COLS) throw invalid();
    if (!FORMAT_IDS.includes(value as FormatId)) throw invalid();
    if (value !== "auto") formats[cellName(cell.row, cell.col)] = value as FormatId;
  }
  const now = new Date().toISOString();
  return {
    format: OHOJA_FORMAT,
    version: OHOJA_VERSION,
    id: raw.id,
    title: text(raw.title, "", 200),
    created_at: text(raw.created_at, now, 40),
    updated_at: text(raw.updated_at, now, 40),
    rows,
    cols,
    cells,
    formats,
  };
}
