/** Editor files that are not `.odoc`: import picker and exports (src-tauri/src/editor_files.rs). */
import { call } from "./client";

export type ExportFormat = "docx" | "dotx" | "html";

/** Saves bytes built by the UI; the path, or null if the user cancels. */
export const saveEditorExport = (format: ExportFormat, title: string, bytes: Uint8Array) =>
  call<string | null>("editor_save_export", { format, title, bytes: Array.from(bytes) });

/** Builds the PDF of a `.odoc` (its JSON text) in Rust and saves it; null if cancelled. */
export const exportEditorPdf = (content: string) => call<string | null>("editor_export_pdf", { content });

/**
 * Reads the answer of `editor_pick_import`: name length (u32, little endian),
 * name in UTF-8, then the file. Empty means the picker was closed.
 */
export function unframePicked(raw: ArrayBuffer | Uint8Array | number[]): { name: string; bytes: Uint8Array } | null {
  const data = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
  if (data.byteLength < 4) return null;
  const length = new DataView(data.buffer, data.byteOffset, data.byteLength).getUint32(0, true);
  if (4 + length > data.byteLength) return null;
  return {
    name: new TextDecoder().decode(data.subarray(4, 4 + length)),
    bytes: data.subarray(4 + length),
  };
}

/** The system file picker for .docx, .txt and .md; null if closed. */
export const pickImportFile = async () =>
  unframePicked(await call<ArrayBuffer | number[]>("editor_pick_import"));
