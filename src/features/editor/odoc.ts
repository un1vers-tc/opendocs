/**
 * The `.odoc` file format: plain JSON with the TipTap document, the page
 * settings, the document style, header, footer and the timestamps. `version`
 * lets a newer app change the format while older ones refuse it with a clear
 * message. The exporters (io/) read this type:
 *
 * - `content`: TipTap JSON. Nodes: paragraph, heading (1–3), bulletList,
 *   orderedList, listItem, blockquote, codeBlock, horizontalRule, hardBreak,
 *   image (`src` is always a `data:image/…;base64` URL, `alt` "" = decorative),
 *   table/tableRow/tableHeader/tableCell. Marks: bold, italic, underline,
 *   strike, code, link (`href`), textStyle (`fontFamily` = a FONTS stack,
 *   `fontSize` = "12pt"). Paragraph and heading attrs: `textAlign`
 *   (left/center/right/justify or null), `lineHeight` ("1"…"2" or null),
 *   `indent` (0–8 steps of 1.27 cm). Null means "the document style".
 * - `style`: default font, size, line spacing and alignment of the text
 *   (the alignment applies to paragraphs; headings stay left unless their
 *   `textAlign` says otherwise; headings are bold).
 * - `header` / `footer`: plain text; `{página}` and `{páginas}` are the page
 *   number and the page count (see `pageFieldParts`).
 */
import type { JSONContent } from "@tiptap/core";
import { ApiError } from "../../lib/api/errors";

export const ODOC_FORMAT = "opendocx-odoc";
export const ODOC_VERSION = 1;
/** Largest document the backend saves (`MAX_BYTES` in src-tauri/src/odoc.rs). */
export const MAX_ODOC_BYTES = 50 * 1024 * 1024;

export type Orientation = "portrait" | "landscape";

/** Margins in millimetres. */
export interface Margins {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface PageSettings {
  orientation: Orientation;
  margins: Margins;
}

export type FontId = "sans" | "serif" | "mono";
export type DocAlign = "left" | "justify";

/** Default look of the text; paragraphs and marks may override it. */
export interface DocStyle {
  font: FontId;
  size_pt: number;
  /** One of LINE_SPACINGS (layout.ts). */
  line_height: string;
  align: DocAlign;
}

export const DEFAULT_STYLE: DocStyle = { font: "sans", size_pt: 12, line_height: "1.15", align: "left" };

/** «Trabajo de clase» (task 4.11): Arial / Liberation Sans 12 pt, 1.5 spacing, justified. */
export const CLASS_STYLE: DocStyle = { font: "sans", size_pt: 12, line_height: "1.5", align: "justify" };

export interface OdocDocument {
  format: typeof ODOC_FORMAT;
  version: number;
  /** Letters, digits and hyphens: it names the backup folder. */
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  page: PageSettings;
  style: DocStyle;
  header: string;
  footer: string;
  content: JSONContent;
}

export const A4_MM = { width: 210, height: 297 } as const;

export const MARGIN_PRESETS = {
  normal: { top: 25, right: 25, bottom: 25, left: 25 },
  narrow: { top: 12.7, right: 12.7, bottom: 12.7, left: 12.7 },
  wide: { top: 25, right: 50, bottom: 25, left: 50 },
} as const satisfies Record<string, Margins>;

export const EMPTY_CONTENT: JSONContent = { type: "doc", content: [{ type: "paragraph" }] };

export function newDocument(title: string, now: Date = new Date()): OdocDocument {
  const stamp = now.toISOString();
  return {
    format: ODOC_FORMAT,
    version: ODOC_VERSION,
    id: crypto.randomUUID(),
    title,
    created_at: stamp,
    updated_at: stamp,
    page: { orientation: "portrait", margins: { ...MARGIN_PRESETS.normal } },
    style: { ...DEFAULT_STYLE },
    header: "",
    footer: "",
    content: structuredClone(EMPTY_CONTENT),
  };
}

export function serialize(doc: OdocDocument): string {
  return JSON.stringify(doc);
}

const invalid = () => new ApiError({ code: "odoc_invalid" });

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function text(value: unknown, fallback: string, max: number): string {
  return typeof value === "string" ? value.slice(0, max) : fallback;
}

function margin(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value)
    ? Math.min(100, Math.max(0, value))
    : fallback;
}

const DATA_IMAGE = /^data:image\/(png|jpe?g|gif|webp);base64,[A-Za-z0-9+/=]+$/;

/**
 * Drops what a document must not contain: images that are not embedded (they
 * would load from the network) and anything that is not a node object.
 */
export function sanitizeContent(node: unknown): JSONContent | null {
  if (!isRecord(node) || typeof node.type !== "string") return null;
  if (node.type === "image") {
    const src = isRecord(node.attrs) ? node.attrs.src : undefined;
    if (typeof src !== "string" || !DATA_IMAGE.test(src)) return null;
  }
  const out: JSONContent = { ...(node as JSONContent) };
  if (Array.isArray(node.content)) {
    out.content = node.content.flatMap((child) => sanitizeContent(child) ?? []);
  }
  return out;
}

/** Reads and checks the JSON text of a `.odoc` file. Throws `ApiError` (odoc_invalid, odoc_too_new). */
export function parseOdoc(source: string): OdocDocument {
  let raw: unknown;
  try {
    raw = JSON.parse(source);
  } catch {
    throw invalid();
  }
  if (!isRecord(raw) || raw.format !== ODOC_FORMAT) throw invalid();
  if (typeof raw.version !== "number" || !Number.isInteger(raw.version) || raw.version < 1) {
    throw invalid();
  }
  if (raw.version > ODOC_VERSION) throw new ApiError({ code: "odoc_too_new" });
  if (typeof raw.id !== "string" || !/^[A-Za-z0-9-]{1,64}$/.test(raw.id)) throw invalid();
  const content = sanitizeContent(raw.content);
  if (!content || content.type !== "doc") throw invalid();

  const page = isRecord(raw.page) ? raw.page : {};
  const style = isRecord(raw.style) ? raw.style : {};
  const m = isRecord(page.margins) ? page.margins : {};
  const defaults = MARGIN_PRESETS.normal;
  const now = new Date().toISOString();
  return {
    format: ODOC_FORMAT,
    version: ODOC_VERSION,
    id: raw.id,
    title: text(raw.title, "", 200),
    created_at: text(raw.created_at, now, 40),
    updated_at: text(raw.updated_at, now, 40),
    page: {
      orientation: page.orientation === "landscape" ? "landscape" : "portrait",
      margins: {
        top: margin(m.top, defaults.top),
        right: margin(m.right, defaults.right),
        bottom: margin(m.bottom, defaults.bottom),
        left: margin(m.left, defaults.left),
      },
    },
    style: {
      font: style.font === "serif" || style.font === "mono" ? style.font : "sans",
      size_pt:
        typeof style.size_pt === "number" && style.size_pt >= 6 && style.size_pt <= 96
          ? style.size_pt
          : DEFAULT_STYLE.size_pt,
      line_height:
        typeof style.line_height === "string" && /^[12](\.\d{1,2})?$/.test(style.line_height)
          ? style.line_height
          : DEFAULT_STYLE.line_height,
      align: style.align === "justify" ? "justify" : "left",
    },
    header: text(raw.header, "", 300),
    footer: text(raw.footer, "", 300),
    content,
  };
}

/** Page-number fields of the header and footer (accents and capitals do not matter). */
export const PAGE_FIELD = "{página}";
export const PAGES_FIELD = "{páginas}";

export type FieldPart = { kind: "text"; text: string } | { kind: "page" } | { kind: "pages" };

/**
 * Splits a header or footer into text and page-number fields, for the
 * exporters (Word PAGE / NUMPAGES fields, Typst counters) and the page view.
 */
export function pageFieldParts(line: string): FieldPart[] {
  const parts: FieldPart[] = [];
  const re = /\{p[aá]gina(s?)\}/giu;
  let last = 0;
  for (let m = re.exec(line); m; m = re.exec(line)) {
    if (m.index > last) parts.push({ kind: "text", text: line.slice(last, m.index) });
    parts.push({ kind: m[1] ? "pages" : "page" });
    last = m.index + m[0].length;
  }
  if (last < line.length) parts.push({ kind: "text", text: line.slice(last) });
  return parts;
}

/** The header or footer as shown for page `page` of `pages`. */
export function fillPageFields(line: string, page: number, pages: number): string {
  return pageFieldParts(line)
    .map((p) => (p.kind === "text" ? p.text : String(p.kind === "page" ? page : pages)))
    .join("");
}

/** Header of a class paper: "Nombre — Asignatura". */
export function classHeader(author: string, subject: string): string {
  return [author.trim(), subject.trim()].filter(Boolean).join(" — ");
}

export const CLASS_FOOTER = `Página ${PAGE_FIELD} de ${PAGES_FIELD}`;

/**
 * A new «Trabajo de clase»: class style, header with the name, footer with
 * "Página X de Y" and the usual sections as bold headings.
 */
export function classPaper(
  options: { author: string; subject: string; title: string; sections: readonly string[] },
  now: Date = new Date(),
): OdocDocument {
  const title = options.title.trim() || options.subject.trim();
  const doc = newDocument(title, now);
  doc.style = { ...CLASS_STYLE };
  doc.header = classHeader(options.author, options.subject);
  doc.footer = CLASS_FOOTER;
  const heading = (level: number, words: string): JSONContent => ({
    type: "heading",
    attrs: { level },
    content: words ? [{ type: "text", text: words }] : undefined,
  });
  doc.content = {
    type: "doc",
    content: [
      heading(1, title),
      ...options.sections.flatMap((section) => [heading(2, section), { type: "paragraph" }]),
    ],
  };
  return doc;
}

/** Page size in millimetres for the orientation. */
export function pageSize(page: PageSettings): { width: number; height: number } {
  return page.orientation === "landscape"
    ? { width: A4_MM.height, height: A4_MM.width }
    : { width: A4_MM.width, height: A4_MM.height };
}
