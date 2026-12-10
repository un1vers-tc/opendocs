/**
 * The `.odoc` file format: plain JSON with the TipTap document, the page
 * settings and the timestamps. `version` lets a newer app change the format
 * while older ones refuse it with a clear message.
 */
import type { JSONContent } from "@tiptap/core";
import { ApiError } from "../../lib/api/errors";

export const ODOC_FORMAT = "opendocx-odoc";
export const ODOC_VERSION = 1;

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

export interface OdocDocument {
  format: typeof ODOC_FORMAT;
  version: number;
  /** Letters, digits and hyphens: it names the backup folder. */
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  page: PageSettings;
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
    header: text(raw.header, "", 300),
    footer: text(raw.footer, "", 300),
    content,
  };
}

/** Page size in millimetres for the orientation. */
export function pageSize(page: PageSettings): { width: number; height: number } {
  return page.orientation === "landscape"
    ? { width: A4_MM.height, height: A4_MM.width }
    : { width: A4_MM.width, height: A4_MM.height };
}
