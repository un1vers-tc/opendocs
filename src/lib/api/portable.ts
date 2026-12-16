/**
 * `.opendocx.json` files and the exact PDF of a Word template
 * (src-tauri/src/portable.rs, crates/core/src/portable.rs).
 */
import { call } from "./client";
import type { DocKind } from "./types";

export interface DocumentImport {
  /** The local document to open. */
  id: string;
  kind: DocKind;
  /**
   * `added`: a draft was added · `copied_as_draft`: the file held an issued
   * document, a new draft has its data (no number) · `already_present`: nothing changed.
   */
  outcome: "added" | "copied_as_draft" | "already_present";
  /** Number of the document in the file. */
  number: string | null;
  client: "none" | "linked" | "added" | "not_added" | "erased";
  /** The file's IRPF rate is not offered in Ajustes: the draft has the default one. */
  irpf_changed: boolean;
}

/** Saves document `id` as an `.opendocx.json` file in the output folder; returns its path. */
export const exportDocumentFile = (id: string) => call<string>("export_document_file", { id });

/** Imports a document file (never overwrites or renumbers an issued invoice). */
export const importDocumentFile = (bytes: Uint8Array) =>
  call<DocumentImport>("import_document_file", { bytes: Array.from(bytes) });

/** Saves a template file built by `buildTemplateFile`; returns its path. */
export const saveTemplateFile = (id: string, bytes: Uint8Array) =>
  call<string>("save_template_file", { id, bytes: Array.from(bytes) });

/** True on a computer with LibreOffice installed. */
export const exactPdfAvailable = () => call<boolean>("exact_pdf_available");

/** Converts a filled template (fonts already Liberation) to PDF with LibreOffice; returns its path. */
export const exportExactPdf = (id: string, bytes: Uint8Array) =>
  call<string>("export_exact_pdf", { id, bytes: Array.from(bytes) });
