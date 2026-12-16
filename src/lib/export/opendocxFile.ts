/**
 * `.opendocx.json` files (PLAN §4, task 5.12): one JSON envelope
 * `{ format, version, … }` for a document or a template.
 *
 * - Documents are written and read by the core (crates/core/src/portable.rs),
 *   which applies the numbering and immutability rules.
 * - Templates are written and read here, because the .docx inside must pass
 *   the same checks as any imported template (`prepareTemplate`): the tags
 *   and colours stored in the file are never trusted, they are read again.
 *
 * A file of a newer version is refused with `too_new` (never half-read).
 */
export const DOCUMENT_FORMAT = "opendocx-document";
export const TEMPLATE_FORMAT = "opendocx-template";
export const FILE_VERSION = 1;
/** Base64 of the largest template (20 MiB) plus the envelope. */
export const MAX_FILE_BYTES = 30 * 1024 * 1024;
const MAX_NAME_CHARS = 80;

export type OpendocxFileProblem = "not_opendocx" | "too_new" | "damaged" | "too_big";

export class OpendocxFileError extends Error {
  readonly code: OpendocxFileProblem;
  constructor(code: OpendocxFileProblem) {
    super(code);
    this.name = "OpendocxFileError";
    this.code = code;
  }
}

function fail(code: OpendocxFileProblem): never {
  throw new OpendocxFileError(code);
}

export function toBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let at = 0; at < bytes.length; at += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(binary);
}

export function fromBase64(text: string): Uint8Array {
  const clean = text.replace(/\s+/g, "");
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(clean) || clean.length % 4 !== 0) fail("damaged");
  const binary = atob(clean);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function envelope(bytes: Uint8Array): Record<string, unknown> {
  if (bytes.length > MAX_FILE_BYTES) fail("too_big");
  let value: unknown;
  try {
    value = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch {
    fail("not_opendocx");
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) fail("not_opendocx");
  const data = value as Record<string, unknown>;
  if (data.format !== DOCUMENT_FORMAT && data.format !== TEMPLATE_FORMAT) fail("not_opendocx");
  if (typeof data.version !== "number" || !Number.isInteger(data.version) || data.version < 1) fail("not_opendocx");
  if (data.version > FILE_VERSION) fail("too_new");
  return data;
}

/** What a picked `.opendocx.json` file holds (only the envelope is checked here). */
export function fileKind(bytes: Uint8Array): "document" | "template" {
  return envelope(bytes).format === TEMPLATE_FORMAT ? "template" : "document";
}

export interface TemplateFileData {
  name: string;
  tags: string[];
  style: unknown;
}

/** The file for an imported template; `docx` is its stored .docx. */
export function buildTemplateFile(template: TemplateFileData, docx: Uint8Array, now = new Date()): Uint8Array {
  const file = {
    format: TEMPLATE_FORMAT,
    version: FILE_VERSION,
    exported_at: now.toISOString(),
    template: { name: template.name, tags: template.tags, style: template.style },
    docx: toBase64(docx),
  };
  return new TextEncoder().encode(JSON.stringify(file, null, 2));
}

/** Name and .docx of a template file; the .docx still has to pass `prepareTemplate`. */
export function readTemplateFile(bytes: Uint8Array): { name: string; docx: Uint8Array } {
  const data = envelope(bytes);
  if (data.format !== TEMPLATE_FORMAT) fail("not_opendocx");
  const template = data.template as { name?: unknown } | undefined;
  const name = typeof template?.name === "string" ? template.name.trim().slice(0, MAX_NAME_CHARS) : "";
  if (!name || typeof data.docx !== "string") fail("damaged");
  return { name, docx: fromBase64(data.docx) };
}
