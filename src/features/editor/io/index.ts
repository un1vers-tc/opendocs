/**
 * Import and export of editor documents (tasks 4.8, 4.9, 4.10).
 *
 * TODO(4.8–4.10, expert): these are stubs so the ribbon can call them. Replace
 * each body with the real converter, keeping the signatures:
 * - importFile: .docx (mammoth → DOMPurify → TipTap), .txt, .md (markdown-it).
 *   Without a file, the system picker (desktop); on phones the caller passes
 *   the File of an <input type="file">. Returns the parts of a new document.
 * - exportDocx / exportDotx / exportHtml / exportPdf: write the file (output
 *   folder or a save dialog) and return its path; null if the user cancels.
 * The `.odoc` model they read is documented in ../odoc.ts (content, style,
 * page, header/footer with `{página}` / `{páginas}` → `pageFieldParts`).
 * Until then they throw ApiError "not_implemented", which the editor shows
 * as a plain message.
 */
import type { JSONContent } from "@tiptap/core";
import { ApiError } from "../../../lib/api/errors";
import type { OdocDocument } from "../odoc";

/** What an imported file becomes; the editor wraps it in a new `.odoc`. */
export interface ImportedDocument {
  kind: "docx" | "txt" | "md";
  title: string;
  header: string;
  footer: string;
  content: JSONContent;
}

const pending = (): never => {
  throw new ApiError({ code: "not_implemented" });
};

/** Opens a .docx, .txt or .md file as a new document; null if cancelled. */
export async function importFile(_file?: File): Promise<ImportedDocument | null> {
  return pending();
}

/** Word document (.docx) with headings, header/footer, page numbers and alt text. */
export async function exportDocx(_doc: OdocDocument): Promise<string | null> {
  return pending();
}

/** Word template (.dotx): the .docx bytes with the template content type. */
export async function exportDotx(_doc: OdocDocument): Promise<string | null> {
  return pending();
}

/** Standalone web page (`lang="es"`, images inside). */
export async function exportHtml(_doc: OdocDocument): Promise<string | null> {
  return pending();
}

/** Tagged PDF through Typst, with title, language and page numbers. */
export async function exportPdf(_doc: OdocDocument): Promise<string | null> {
  return pending();
}
