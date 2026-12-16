/**
 * Opening .xlsx and .csv files as a sheet, and exporting a sheet to .xlsx
 * (built in Rust, crates/export/src/sheet.rs) or .csv (built here). Saving
 * goes through Rust and the system dialog, or the output folder on phones
 * (src-tauri/src/editor_files.rs), one export at a time as in the editor.
 */
import { exportSheetXlsx, saveEditorExport } from "../../../lib/api/editorFiles";
import { ApiError } from "../../../lib/api/errors";
import { es } from "../../../lib/i18n/es";
import { single } from "../../editor/io/single";
import { cellName } from "../address";
import { MAX_CELL_CHARS, MAX_COLS, MAX_ROWS, NEW_COLS, NEW_ROWS, newSheet } from "../ohoja";
import { buildCsv, csvBytes, decodeCsv, parseCsv, type CsvOptions } from "./csv";
import { loadFormulaNames } from "./formulas";
import { csvRows, xlsxModel, type SheetSource } from "./model";
import { readXlsx, type ImportedSheet, type ImportNotes } from "./xlsx";

export type { CsvOptions, CsvSeparator } from "./csv";
export { CSV_DEFAULTS } from "./csv";
export type { ImportedSheet, ImportNotes } from "./xlsx";
export type { SheetSource } from "./model";

/** Same limit as the editor's imports and `.ohoja` files (50 MiB). */
export const MAX_SHEET_IMPORT_BYTES = 50 * 1024 * 1024;

export function sheetImportKind(name: string): "xlsx" | "csv" | null {
  const ext = /\.([^.\\/]+)$/.exec(name.trim())?.[1]?.toLowerCase();
  return ext === "xlsx" ? "xlsx" : ext === "csv" ? "csv" : null;
}

/** The file name without folder and extension. */
const titleOf = (name: string) =>
  (name.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "").trim().slice(0, 200);

/** A CSV as a sheet: every cell as typed (12,50 · 15 % · 31/12/2026), never a formula. */
export function readCsv(bytes: Uint8Array, title: string): ImportedSheet {
  const sheet = newSheet(title);
  const notes: ImportNotes = { macros: false, valuesOnly: 0, sheets: 1, opened: "", cut: false };
  let lastRow = -1;
  let lastCol = -1;
  parseCsv(decodeCsv(bytes)).forEach((cells, row) => {
    cells.forEach((value, col) => {
      if (value.trim() === "") return;
      if (row >= MAX_ROWS || col >= MAX_COLS) {
        notes.cut = true;
        return;
      }
      // A CSV holds values: «=…» stays text (the sheet hides the ').
      sheet.cells[cellName(row, col)] = (value.startsWith("=") ? `'${value}` : value).slice(0, MAX_CELL_CHARS);
      lastRow = Math.max(lastRow, row);
      lastCol = Math.max(lastCol, col);
    });
  });
  sheet.rows = Math.max(lastRow + 1, NEW_ROWS);
  sheet.cols = Math.max(lastCol + 1, NEW_COLS);
  return { sheet, notes };
}

/**
 * Opens an .xlsx or .csv chosen in an `<input type="file">`. Throws `ApiError`
 * (import_unsupported, sheet_too_big, import_damaged).
 */
export async function importSheetFile(file: File): Promise<ImportedSheet> {
  const kind = sheetImportKind(file.name);
  if (!kind) throw new ApiError({ code: "import_unsupported" });
  if (file.size > MAX_SHEET_IMPORT_BYTES) throw new ApiError({ code: "sheet_too_big" });
  const bytes = new Uint8Array(await file.arrayBuffer());
  const title = titleOf(file.name);
  return kind === "csv" ? readCsv(bytes, title) : readXlsx(bytes, title, await loadFormulaNames());
}

/** What to tell the user after opening a file, in plain words (empty if nothing). */
export function importNotesText(notes: ImportNotes): string[] {
  const t = es.hoja.imported;
  const out: string[] = [];
  if (notes.sheets > 1) out.push(t.sheets.replace("{n}", String(notes.sheets)).replace("{name}", notes.opened));
  if (notes.macros) out.push(t.macros);
  if (notes.valuesOnly > 0) {
    out.push((notes.valuesOnly === 1 ? t.valuesOnlyOne : t.valuesOnly).replace("{n}", String(notes.valuesOnly)));
  }
  if (notes.cut) {
    out.push(t.cut.replace("{rows}", String(MAX_ROWS)).replace("{cols}", String(MAX_COLS)));
  }
  return out;
}

/** Saves the sheet as .xlsx; the saved path, or null if cancelled. */
export async function exportXlsx(source: SheetSource): Promise<string | null> {
  return single(es.hoja.exporting.xlsx, async () =>
    exportSheetXlsx(JSON.stringify(xlsxModel(source, await loadFormulaNames()))),
  );
}

/** Saves the sheet's values as .csv; the saved path, or null if cancelled. */
export async function exportCsv(source: SheetSource, options: CsvOptions): Promise<string | null> {
  return single(es.hoja.exporting.csv, async () =>
    saveEditorExport("csv", source.title, csvBytes(buildCsv(csvRows(source), options.separator), options.bom)),
  );
}
