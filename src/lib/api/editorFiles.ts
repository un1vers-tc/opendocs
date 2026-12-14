/** Editor exports that are not `.odoc` (src-tauri/src/editor_files.rs). Imports are read in the web view. */
import { call } from "./client";

export type ExportFormat = "docx" | "dotx" | "html";

/** Saves bytes built by the UI; the path, or null if the user cancels. */
export const saveEditorExport = (format: ExportFormat, title: string, bytes: Uint8Array) =>
  call<string | null>("editor_save_export", { format, title, bytes: Array.from(bytes) });

/** Builds the PDF of a `.odoc` (its JSON text) in Rust and saves it; null if cancelled. */
export const exportEditorPdf = (content: string) => call<string | null>("editor_export_pdf", { content });
