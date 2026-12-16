/** Editor and spreadsheet exports that are not `.odoc` (src-tauri/src/editor_files.rs). Imports are read in the web view. */
import { call } from "./client";

export type ExportFormat = "docx" | "dotx" | "html" | "csv";

/**
 * The raw body of `editor_save_export`: the JSON head's length (u32, little
 * endian), the head `{format, title}`, then the file. Raw bytes instead of a
 * JSON array of numbers, which is about four times bigger (Android's web view
 * cannot send raw bodies, so there Tauri still sends the array).
 */
export function frameExport(format: ExportFormat, title: string, bytes: Uint8Array): Uint8Array {
  const head = new TextEncoder().encode(JSON.stringify({ format, title }));
  const body = new Uint8Array(4 + head.length + bytes.length);
  new DataView(body.buffer).setUint32(0, head.length, true);
  body.set(head, 4);
  body.set(bytes, 4 + head.length);
  return body;
}

/** Saves bytes built by the UI; the path, or null if the user cancels. */
export const saveEditorExport = (format: ExportFormat, title: string, bytes: Uint8Array) =>
  call<string | null>("editor_save_export", frameExport(format, title, bytes));

/** Builds the PDF of a `.odoc` (its JSON text) in Rust and saves it; null if cancelled. */
export const exportEditorPdf = (content: string) => call<string | null>("editor_export_pdf", { content });

/** Builds the .xlsx of a sheet (its JSON model, src/features/hoja/io/model.ts) in Rust and saves it; null if cancelled. */
export const exportSheetXlsx = (content: string) => call<string | null>("sheet_export_xlsx", { content });
