/**
 * Import and export of editor documents (tasks 4.8–4.10). Builders are pure
 * (./import, ./docx, ./html; the PDF in crates/export/src/editor.rs); saving
 * always goes through Rust and the system dialog (src-tauri/src/editor_files.rs).
 */
import { exportEditorPdf, pickImportFile, saveEditorExport } from "../../../lib/api/editorFiles";
import { serialize, type OdocDocument } from "../odoc";
import { buildDocx, buildDotx } from "./docx";
import { buildHtml } from "./html";
import { cleanContentImages } from "./images";
import { importBytes, type ImportedDocument } from "./import";

export type { ImportedDocument, ImportKind } from "./import";
export { PAGE_FIELD, PAGES_FIELD, PAGE_X_OF_Y } from "./fields";

/**
 * Opens a .docx, .txt or .md. With `file` (an `<input type="file">` or a
 * dropped file, which also works on phones) that file is read; without it
 * the system file picker opens. Null if the user closes the picker.
 * Throws `ApiError` (import_unsupported, import_too_big, import_damaged…).
 */
export async function importFile(file?: File): Promise<ImportedDocument | null> {
  if (file) return importBytes(file.name, new Uint8Array(await file.arrayBuffer()));
  const picked = await pickImportFile();
  return picked ? importBytes(picked.name, picked.bytes) : null;
}

/** Saves the document as .docx; the saved path, or null if cancelled. */
export async function exportDocx(doc: OdocDocument): Promise<string | null> {
  return saveEditorExport("docx", doc.title, await buildDocx(doc));
}

/** Saves the document as a Word template (.dotx); the path, or null. */
export async function exportDotx(doc: OdocDocument): Promise<string | null> {
  return saveEditorExport("dotx", doc.title, await buildDotx(doc));
}

/** Saves the document as one standalone web page (.html); the path, or null. */
export async function exportHtml(doc: OdocDocument): Promise<string | null> {
  return saveEditorExport("html", doc.title, new TextEncoder().encode(buildHtml(doc)));
}

/** Saves the document as a tagged PDF built in Rust (images without metadata); the path, or null. */
export async function exportPdf(doc: OdocDocument): Promise<string | null> {
  return exportEditorPdf(serialize({ ...doc, content: cleanContentImages(doc.content) }));
}
