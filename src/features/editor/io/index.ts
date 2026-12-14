/**
 * Import and export of editor documents (tasks 4.8–4.10). Builders are pure
 * (./import, ./docx, ./html; the PDF in crates/export/src/editor.rs); saving
 * always goes through Rust and the system dialog (src-tauri/src/editor_files.rs).
 * One export runs at a time: a second click while a slow one (a long PDF)
 * is still running only says to wait.
 */
import { exportEditorPdf, saveEditorExport } from "../../../lib/api/editorFiles";
import { ApiError } from "../../../lib/api/errors";
import { es } from "../../../lib/i18n/es";
import { announce } from "../../../lib/ui/toast.svelte";
import { serialize, type OdocDocument } from "../odoc";
import { buildDocx, buildDotx } from "./docx";
import { buildHtml } from "./html";
import { cleanContentImages } from "./images";
import { importBytes, MAX_IMPORT_BYTES, type ImportedDocument } from "./import";

export type { ImportedDocument, ImportKind } from "./import";
export { PAGE_FIELD, PAGES_FIELD, PAGE_X_OF_Y } from "./fields";

/**
 * Opens a .docx, .txt or .md chosen in an `<input type="file">` (or dropped),
 * which works the same on computers and phones.
 * Throws `ApiError` (import_unsupported, import_too_big, import_damaged…).
 */
export async function importFile(file: File): Promise<ImportedDocument> {
  if (file.size > MAX_IMPORT_BYTES) throw new ApiError({ code: "import_too_big" });
  return importBytes(file.name, new Uint8Array(await file.arrayBuffer()));
}

let exporting = false;

/** True while an export is being built or saved. */
export const isExporting = (): boolean => exporting;

/** Runs one export at a time; null (and «wait») if another is running. */
async function single(working: string, run: () => Promise<string | null>): Promise<string | null> {
  if (exporting) {
    announce(es.editor.exportBusy);
    return null;
  }
  exporting = true;
  announce(working);
  try {
    return await run();
  } finally {
    exporting = false;
  }
}

/** Saves the document as .docx; the saved path, or null if cancelled. */
export async function exportDocx(doc: OdocDocument): Promise<string | null> {
  return single(es.editor.exporting.word, async () => saveEditorExport("docx", doc.title, await buildDocx(doc)));
}

/** Saves the document as a Word template (.dotx); the path, or null. */
export async function exportDotx(doc: OdocDocument): Promise<string | null> {
  return single(es.editor.exporting.word, async () => saveEditorExport("dotx", doc.title, await buildDotx(doc)));
}

/** Saves the document as one standalone web page (.html); the path, or null. */
export async function exportHtml(doc: OdocDocument): Promise<string | null> {
  return single(es.editor.exporting.html, () =>
    saveEditorExport("html", doc.title, new TextEncoder().encode(buildHtml(doc))),
  );
}

/** Saves the document as a tagged PDF built in Rust (images without metadata); the path, or null. */
export async function exportPdf(doc: OdocDocument): Promise<string | null> {
  return single(es.editor.exporting.pdf, () =>
    exportEditorPdf(serialize({ ...doc, content: cleanContentImages(doc.content) })),
  );
}
