/**
 * Word templates imported by the user (docs/PLANTILLAS.md): check a
 * pre-tagged .docx, fill it from an issued document, and turn .docx into
 * .dotx and back by rewriting the main content type in `[Content_Types].xml`
 * (every other byte of the package stays the same).
 *
 * Engine: docxtemplater (MIT) on pizzip (MIT OR GPL-3.0). Tag names are
 * forgiving: `{Número}`, `{ numero }` and `{numero}` are the same tag.
 * The list of tags lives in crates/core/src/templates.rs (`TAGS`,
 * `LINE_TAGS`); `templateData` builds exactly those keys.
 */
import Docxtemplater from "docxtemplater";
import tagLister from "docxtemplater/js/get-tags.js";
import PizZip from "pizzip";
import type { DocKind, Document, Unit } from "../api/types";
import { displayDate } from "../dates";
import { formatEuros } from "../money";
import { formatMilli, formatPercent } from "../numbers";
import { templateStyle, type TemplateStyle } from "./templateLook";
import { normalizeTag } from "./templateNeeds";

const CONTENT_TYPES = "[Content_Types].xml";
const CORE_PROPS = "docProps/core.xml";
const DOCX_MAIN = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const DOTX_MAIN = "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";
const NBSP = "\u00a0";

/** Why a file cannot be used as a template. */
export type TemplateFileProblem = "not_docx" | "macros" | "external" | "syntax" | "too_big";

export class TemplateFileError extends Error {
  readonly code: TemplateFileProblem;
  /** For `syntax`: the badly written tags, as they appear in the file. */
  readonly tags: string[];

  constructor(code: TemplateFileProblem, tags: string[] = []) {
    super(code);
    this.name = "TemplateFileError";
    this.code = code;
    this.tags = tags;
  }
}

export interface FillExtras {
  /** Footer text (may be empty): the `{pie}` tag. See `footerOf`. */
  footer: string;
}

/**
 * The footer frozen in the issued document (`footer_text`, migration 002 on
 * main), else the current one from Ajustes.
 */
export function footerOf(doc: Document, current: string): string {
  return doc.footer_text ?? current;
}

// Same wording as the built-in .docx and the PDF.
const KIND_TITLE: Record<DocKind, string> = {
  factura: "Factura",
  rectificativa: "Factura rectificativa",
  presupuesto: "Presupuesto",
  albaran: "Albarán",
};
const UNIT_LABEL: Record<Unit, string> = { m2: "m²", ml: "ml", h: "h", ud: "ud" };
const ISP_RATE = "inversión del sujeto pasivo";

export { normalizeTag };

function percent(bp: number): string {
  return `${formatPercent(bp)}${NBSP}%`;
}

function place(postalCode: string, city: string, province: string): string {
  const line = [postalCode, city].filter((s) => s !== "").join(" ");
  if (line && province) return `${line} (${province})`;
  return line || province;
}

/** The values of every tag for `doc` (its frozen snapshot once issued). */
export function templateData(doc: Document, extras: FillExtras): Record<string, unknown> {
  const issuer = doc.issuer;
  const client = doc.client;
  return {
    tipo: KIND_TITLE[doc.kind],
    numero: doc.display_number ?? "",
    fecha: displayDate(doc.issue_date),
    fecha_operacion: displayDate(doc.operation_date ?? doc.issue_date),
    vencimiento: displayDate(doc.due_date),
    emisor_nombre: issuer?.legal_name ?? "",
    emisor_nif: issuer?.nif ?? "",
    emisor_direccion: issuer?.address ?? "",
    emisor_poblacion: issuer ? place(issuer.postal_code, issuer.city, issuer.province) : "",
    emisor_telefono: issuer?.phone ?? "",
    emisor_email: issuer?.email ?? "",
    iban: issuer?.iban ?? "",
    cliente_nombre: client?.name ?? "",
    cliente_nif: client?.nif ?? "",
    cliente_direccion: client?.address ?? "",
    cliente_poblacion: client ? place(client.postal_code, client.city, client.province) : "",
    cliente_pais: client && client.country !== "ES" ? client.country : "",
    lineas: doc.lines.map((line) => ({
      descripcion: line.description,
      cantidad: formatMilli(line.quantity_milli),
      unidad: UNIT_LABEL[line.unit],
      precio: formatEuros(line.unit_price_cents),
      importe: formatEuros(line.amount_cents),
    })),
    base: formatEuros(doc.base_cents),
    iva_porcentaje: doc.iva_mode === "isp" ? ISP_RATE : percent(doc.iva_bp),
    iva: formatEuros(doc.iva_cents),
    con_irpf: doc.irpf_bp > 0,
    irpf_porcentaje: percent(doc.irpf_bp),
    irpf: formatEuros(doc.irpf_cents === 0 ? 0 : -doc.irpf_cents),
    total: formatEuros(doc.total_cents),
    texto_legal: doc.legal_text,
    notas: doc.notes,
    motivo_rectificacion: doc.rectification_reason ?? "",
    pie: extras.footer,
  };
}

/** Looks tags up by their normalized name; `{.}` is the current value. */
function parser(tag: string) {
  const name = normalizeTag(tag);
  return {
    get(scope: unknown): unknown {
      if (name === ".") return scope;
      if (scope === null || typeof scope !== "object") return undefined;
      return Object.hasOwn(scope, name) ? (scope as Record<string, unknown>)[name] : undefined;
    },
  };
}

const OPTIONS = {
  paragraphLoop: true, // a section alone in its paragraphs leaves no empty lines
  linebreaks: true, // line breaks in addresses, legal text and notes become w:br
  stripInvalidXMLChars: true,
  nullGetter: () => "", // unknown tags stay empty
  parser,
};

function load(bytes: Uint8Array): PizZip {
  try {
    return new PizZip(bytes);
  } catch {
    throw new TemplateFileError("not_docx");
  }
}

/** `docx`, `dotx`, or an error for anything else (macros included). */
function mainType(zip: PizZip): "docx" | "dotx" {
  const types = zip.file(CONTENT_TYPES)?.asText();
  if (!types || !zip.file("word/document.xml")) throw new TemplateFileError("not_docx");
  if (/macroEnabled/i.test(types)) throw new TemplateFileError("macros");
  if (types.includes(DOCX_MAIN)) return "docx";
  if (types.includes(DOTX_MAIN)) return "dotx";
  throw new TemplateFileError("not_docx");
}

/** Most parts a real template has; more looks like a "zip bomb". */
export const MAX_PARTS = 2000;
/** Most bytes once unzipped (a "zip bomb" would fill the phone's memory). */
export const MAX_INFLATED = 100 * 1024 * 1024;

/**
 * True if the package has more than MAX_PARTS parts or more than MAX_INFLATED
 * bytes once unzipped. The sizes come from the zip directory, so nothing is
 * unzipped to know it. Also used by the editor's .docx import.
 */
export function zipTooBig(zip: PizZip): boolean {
  const names = Object.keys(zip.files);
  if (names.length > MAX_PARTS) return true;
  const inflated = names.reduce((sum, name) => {
    const entry = zip.files[name] as unknown as { _data?: { uncompressedSize?: number } };
    return sum + (entry._data?.uncompressedSize ?? 0);
  }, 0);
  return inflated > MAX_INFLATED;
}
const EXTERNAL = /TargetMode\s*=\s*["']External["']/i;
const HYPERLINK = /Type\s*=\s*["'][^"']*\/hyperlink["']/i;
const ALT_CHUNK = /Type\s*=\s*["'][^"']*\/aFChunk["']/i;
const ACTIVE_FIELD = /\b(DDE|DDEAUTO|INCLUDE|INCLUDETEXT|INCLUDEPICTURE|IMPORT|LINK)\b/i;

/**
 * Refuses packages that load content from the Internet or carry active parts
 * (remote template, linked images, ActiveX/OLE, altChunk, DDE/INCLUDE fields).
 * The saved copy loses the download mark, so Word would open it unprotected.
 */
function checkPackage(zip: PizZip): void {
  if (zipTooBig(zip)) throw new TemplateFileError("too_big");
  const names = Object.keys(zip.files);
  const refuse = (): never => {
    throw new TemplateFileError("external");
  };
  for (const name of names) {
    const lower = name.toLowerCase();
    if (
      lower.startsWith("word/activex/") ||
      lower.endsWith("vbaproject.bin") ||
      (lower.startsWith("word/embeddings/") && lower.endsWith(".bin"))
    ) {
      refuse();
    }
    if (lower.endsWith(".rels")) {
      for (const rel of zip.file(name)?.asText().match(/<Relationship\b[^>]*>/g) ?? []) {
        if ((EXTERNAL.test(rel) && !HYPERLINK.test(rel)) || ALT_CHUNK.test(rel)) refuse();
      }
    }
    if (/^word\/[^/]+\.xml$/.test(lower)) {
      const xml = zip.file(name)?.asText() ?? "";
      const fields = [
        ...[...xml.matchAll(/<w:instrText\b[^>]*>([^<]*)</g)].map((m) => m[1] ?? ""),
        ...[...xml.matchAll(/\bw:instr\s*=\s*"([^"]*)"/g)].map((m) => m[1] ?? ""),
      ];
      if (fields.some((field) => ACTIVE_FIELD.test(field))) refuse();
    }
  }
}

function generate(zip: PizZip): Uint8Array {
  return zip.generate({ type: "uint8array", compression: "DEFLATE" });
}

function rewrite(bytes: Uint8Array, to: "docx" | "dotx"): Uint8Array {
  const zip = load(bytes);
  if (mainType(zip) === to) return bytes;
  const [from, target] = to === "dotx" ? [DOCX_MAIN, DOTX_MAIN] : [DOTX_MAIN, DOCX_MAIN];
  const types = zip.file(CONTENT_TYPES)?.asText() ?? "";
  zip.file(CONTENT_TYPES, types.split(from).join(target));
  return generate(zip);
}

/** The same package as a Word template (.dotx). */
export const toDotx = (bytes: Uint8Array): Uint8Array => rewrite(bytes, "dotx");
/** The same package as a Word document (.docx). */
export const toDocx = (bytes: Uint8Array): Uint8Array => rewrite(bytes, "docx");

function compile(bytes: Uint8Array, modules: unknown[] = []): Docxtemplater<PizZip> {
  try {
    const options = { ...OPTIONS, modules } as Docxtemplater.DXT.ConstructorOptions;
    return new Docxtemplater(load(bytes), options);
  } catch (error) {
    if (error instanceof TemplateFileError) throw error;
    throw new TemplateFileError("syntax", badTags(error));
  }
}

interface EngineError {
  properties?: { errors?: EngineError[]; xtag?: unknown; id?: unknown };
}

function badTags(error: unknown): string[] {
  const props = (error as EngineError | null)?.properties;
  const all = props?.errors ?? [error as EngineError];
  const tags = all
    .map((e) => e.properties?.xtag)
    .filter((tag): tag is string => typeof tag === "string" && tag.trim() !== "");
  return [...new Set(tags)].slice(0, 10);
}

function paths(tags: Record<string, unknown>, prefix = ""): string[] {
  return Object.entries(tags).flatMap(([raw, inner]) => {
    const path = prefix + normalizeTag(raw);
    const nested = inner && typeof inner === "object" ? paths(inner as Record<string, unknown>, `${path}.`) : [];
    return [path, ...nested];
  });
}

type TagTree = Record<string, unknown>;

function merge(into: TagTree, from: TagTree): TagTree {
  for (const [key, inner] of Object.entries(from)) {
    const target = (into[key] ??= {}) as TagTree;
    if (inner && typeof inner === "object") merge(target, inner as TagTree);
  }
  return into;
}

/**
 * Collects the parsed tags of every templated part (body, headers, footers,
 * properties). Same idea as docxtemplater's InspectModule, which needs lodash.
 */
class TagCollector {
  readonly name = "TagCollector";
  private file: string | null = null;
  private readonly parsed = new Map<string, unknown[]>();
  /** `{@…}` tags: they insert raw XML, so a «&» or «<» in the data breaks the file. */
  readonly raw: string[] = [];

  set(event: { inspect?: { filePath?: string; postparsed?: unknown[] } }): void {
    if (event.inspect?.filePath) this.file = event.inspect.filePath;
    if (event.inspect?.postparsed && this.file) {
      this.parsed.set(this.file, event.inspect.postparsed);
      this.findRaw(event.inspect.postparsed);
    }
  }

  private findRaw(parts: unknown[]): void {
    for (const part of parts as { module?: string; value?: unknown; subparsed?: unknown[] }[]) {
      if (/(^|\/)rawxml$/.test(part.module ?? "") && typeof part.value === "string") this.raw.push(`{@${part.value}}`);
      if (Array.isArray(part.subparsed)) this.findRaw(part.subparsed);
    }
  }

  tags(): TagTree {
    let all: TagTree = {};
    for (const parsed of this.parsed.values()) all = merge(all, tagLister.getTags(parsed));
    return all;
  }
}

export interface PreparedTemplate {
  /** The file to store, always as .docx (a .dotx is converted). */
  bytes: Uint8Array;
  /** Tag paths found, normalized: `numero`, `lineas.descripcion`… */
  tags: string[];
  /** Colour and font of the template, for its PDF (5.13). */
  style: TemplateStyle;
}

/** Checks a file picked by the user and lists its tags (rules: core `check_tags`). */
export function prepareTemplate(file: Uint8Array): PreparedTemplate {
  checkPackage(load(file)); // before anything is unzipped or rewritten
  const bytes = toDocx(file);
  const collector = new TagCollector();
  compile(bytes, [collector]);
  if (collector.raw.length > 0) throw new TemplateFileError("syntax", [...new Set(collector.raw)].slice(0, 10));
  return { bytes, tags: [...new Set(paths(collector.tags()))], style: templateStyle(bytes) };
}

function escapeXml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/** Gives the filled file the document's title (accessibility: a named document). */
/** Sets one element of docProps/core.xml (`dc:title`, `dc:creator`…). */
function setCoreProp(zip: PizZip, tag: string, value: string): void {
  const core = zip.file(CORE_PROPS)?.asText();
  if (!core) return;
  const element = `<${tag}>${escapeXml(value)}</${tag}>`;
  const existing = new RegExp(`<${tag}\\s*/>|<${tag}(\\s[^>]*)?>[\\s\\S]*?</${tag}>`);
  const prefix = tag.split(":")[0];
  let next = core;
  if (existing.test(core)) {
    next = core.replace(existing, element);
  } else if (core.includes(`xmlns:${prefix}=`) && core.includes("</cp:coreProperties>")) {
    next = core.replace("</cp:coreProperties>", `${element}</cp:coreProperties>`);
  }
  zip.file(CORE_PROPS, next);
}

const STYLES = "word/styles.xml";
const SPANISH = '<w:lang w:val="es-ES"/>';

/** Marks the text as Spanish when the template sets no language (WCAG 3.1.1). */
function setSpanish(zip: PizZip): void {
  const styles = zip.file(STYLES)?.asText();
  if (!styles || styles.includes("<w:lang ")) return;
  let next = styles;
  const rPr = /(<w:rPrDefault>\s*<w:rPr>[\s\S]*?)(<\/w:rPr>)/;
  if (rPr.test(styles)) {
    next = styles.replace(rPr, `$1${SPANISH}$2`);
  } else if (/<w:rPrDefault\s*\/>/.test(styles)) {
    next = styles.replace(/<w:rPrDefault\s*\/>/, `<w:rPrDefault><w:rPr>${SPANISH}</w:rPr></w:rPrDefault>`);
  } else if (styles.includes("<w:docDefaults>")) {
    next = styles.replace("<w:docDefaults>", `<w:docDefaults><w:rPrDefault><w:rPr>${SPANISH}</w:rPr></w:rPrDefault>`);
  } else {
    next = styles.replace(
      /(<w:styles\b[^>]*>)/,
      `$1<w:docDefaults><w:rPrDefault><w:rPr>${SPANISH}</w:rPr></w:rPrDefault></w:docDefaults>`,
    );
  }
  zip.file(STYLES, next);
}

/** Fills a stored template with `doc` and returns the .docx bytes. */
export function fillTemplate(template: Uint8Array, doc: Document, extras: FillExtras): Uint8Array {
  const engine = compile(toDocx(template));
  engine.render(templateData(doc, extras));
  const zip = engine.getZip();
  const number = doc.display_number;
  setCoreProp(zip, "dc:title", number ? `${KIND_TITLE[doc.kind]} ${number}` : KIND_TITLE[doc.kind]);
  // The template's author must not appear as the author of the invoice.
  const author = doc.issuer?.legal_name ?? "";
  setCoreProp(zip, "dc:creator", author);
  setCoreProp(zip, "cp:lastModifiedBy", author);
  setSpanish(zip);
  return generate(zip);
}
