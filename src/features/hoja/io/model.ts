/**
 * What is exported of a sheet: the cells for the .xlsx (built in Rust,
 * crates/export/src/sheet.rs) and the rows of a CSV (values only).
 */
import { parseCellName } from "../address";
import type { CellResult } from "../engine";
import { formatDate, type FormatId } from "../format";
import { ENGLISH_ERRORS, toEnglishFormula, type FormulaNames } from "./formulas";
import { spanishNumber } from "./values";

/** The open sheet: what was typed, the formats and the engine's results. */
export interface SheetSource {
  title: string;
  cells: ReadonlyMap<string, string>;
  formats: ReadonlyMap<string, FormatId>;
  get(row: number, col: number): CellResult;
}

type Result =
  | { kind: "number"; value: number }
  | { kind: "text"; value: string }
  | { kind: "bool"; value: boolean }
  | { kind: "error"; code: string };

export type XlsxValue =
  | { kind: "number"; value: number }
  | { kind: "text"; value: string }
  | { kind: "bool"; value: boolean }
  | { kind: "formula"; formula: string; result?: Result };

export interface XlsxCell {
  row: number;
  col: number;
  format?: Exclude<FormatId, "auto">;
  value: XlsxValue;
}

export interface XlsxModel {
  title: string;
  cells: XlsxCell[];
}

/** Filled cells, top to bottom and left to right. */
function filled(source: SheetSource): { row: number; col: number; raw: string; address: string }[] {
  const out: { row: number; col: number; raw: string; address: string }[] = [];
  for (const [address, raw] of source.cells) {
    const at = parseCellName(address);
    if (at && raw !== "") out.push({ ...at, raw, address });
  }
  return out.sort((a, b) => a.row - b.row || a.col - b.col);
}

/** The format a number is shown with: the one chosen, or the one its typing suggests (12,50 € → euros). */
function shownFormat(source: SheetSource, address: string, result: CellResult): FormatId {
  const chosen = source.formats.get(address) ?? "auto";
  return chosen === "auto" && result.kind === "number" ? result.hint : chosen;
}

function resultOf(result: CellResult): Result | undefined {
  switch (result.kind) {
    case "number":
      return { kind: "number", value: result.value };
    case "text":
      return { kind: "text", value: result.value };
    case "boolean":
      return { kind: "bool", value: result.value };
    case "error": {
      const code = ENGLISH_ERRORS[result.type];
      return code ? { kind: "error", code } : undefined;
    }
    default:
      return undefined;
  }
}

/** The JSON model of the .xlsx: formulas the English way, numbers as numbers, formats. */
export function xlsxModel(source: SheetSource, names: FormulaNames): XlsxModel {
  const cells: XlsxCell[] = [];
  for (const { row, col, raw, address } of filled(source)) {
    const result = source.get(row, col);
    const format = shownFormat(source, address, result);
    let value: XlsxValue;
    if (raw.startsWith("=")) {
      value = { kind: "formula", formula: toEnglishFormula(raw, names), result: resultOf(result) };
    } else if (result.kind === "number") {
      value = { kind: "number", value: result.value };
    } else if (result.kind === "boolean") {
      value = { kind: "bool", value: result.value };
    } else if (result.kind === "text") {
      value = { kind: "text", value: result.value };
    } else {
      value = { kind: "text", value: raw };
    }
    const numeric = value.kind === "number" || value.kind === "formula";
    cells.push({ row, col, ...(numeric && format !== "auto" ? { format } : {}), value });
  }
  return { title: source.title, cells };
}

/** Text a spreadsheet would run as a formula when the CSV is opened ("CSV injection"). */
const ACTIVE_START = /^[=+\-@\t\r]/;

/** A cell of the CSV: what the sheet shows, without thousands dots or the € sign. */
export function csvCell(result: CellResult, format: FormatId): string {
  switch (result.kind) {
    case "number":
      switch (format) {
        case "number":
        case "currency":
          return result.value.toFixed(2).replace(".", ",").replace(/^-(0,00)$/, "$1");
        case "percent":
          return `${spanishNumber(result.value * 100)}%`;
        case "date":
          return formatDate(result.value);
        default:
          return spanishNumber(result.value);
      }
    case "text":
      return ACTIVE_START.test(result.value) ? `'${result.value}` : result.value;
    case "boolean":
      return result.value ? "VERDADERO" : "FALSO";
    case "error":
      return result.code;
    default:
      return "";
  }
}

/** Rows of the CSV: from A1 to the last filled row and column. */
export function csvRows(source: SheetSource): string[][] {
  const cells = filled(source);
  const lastRow = cells.reduce((last, c) => Math.max(last, c.row), -1);
  const lastCol = cells.reduce((last, c) => Math.max(last, c.col), -1);
  const rows = Array.from({ length: lastRow + 1 }, () => Array.from({ length: lastCol + 1 }, () => ""));
  for (const { row, col, address } of cells) {
    const result = source.get(row, col);
    rows[row]![col] = csvCell(result, shownFormat(source, address, result));
  }
  return rows;
}
