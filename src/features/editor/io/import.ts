/**
 * Opening Word (.docx), text (.txt) and Markdown (.md) files in the editor.
 *
 * .docx → mammoth (HTML, embedded images as data URIs with their alt text) →
 * DOMPurify → TipTap JSON with the editor's own schema (src/features/editor/setup.ts),
 * so only what the editor supports survives (no scripts, no remote images).
 * The header and footer text of the .docx are read with PizZip, and its PAGE
 * and NUMPAGES fields become `{página}` / `{páginas}`.
 * .md → markdown-it (raw HTML off) → DOMPurify → TipTap JSON. .txt → one
 * paragraph per line.
 */
import { generateJSON, type JSONContent } from "@tiptap/core";
import DOMPurify from "dompurify";
import mammoth from "mammoth";
import MarkdownIt from "markdown-it";
import PizZip from "pizzip";
import { ApiError } from "../../../lib/api/errors";
import { zipTooBig } from "../../../lib/export/template";
import { EMPTY_CONTENT, sanitizeContent } from "../odoc";
import { editorExtensions } from "../setup";
import { PAGE_FIELD, PAGES_FIELD } from "./fields";
import { cleanContentImages } from "./images";

export type ImportKind = "docx" | "txt" | "md";

export interface ImportedDocument {
  kind: ImportKind;
  /** From the .docx properties or the file name. */
  title: string;
  header: string;
  footer: string;
  content: JSONContent;
}

/** Same limit as `.odoc` files and the Rust side (50 MiB). */
export const MAX_IMPORT_BYTES = 50 * 1024 * 1024;
/** The editor's header and footer hold up to 300 characters (odoc.ts). */
const MAX_BAND = 300;
const MAX_TITLE = 200;

export function importKind(name: string): ImportKind | null {
  const ext = /\.([^.\\/]+)$/.exec(name.trim())?.[1]?.toLowerCase();
  if (ext === "docx") return "docx";
  if (ext === "txt" || ext === "text") return "txt";
  if (ext === "md" || ext === "markdown") return "md";
  return null;
}

/** The file name without folder and extension. */
export function titleFromName(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? "";
  return base.replace(/\.[^.]+$/, "").trim().slice(0, MAX_TITLE);
}

/** Text in UTF-8 (with or without BOM); old Windows files fall back to windows-1252. */
export function decodeText(bytes: Uint8Array): string {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bytes);
  } catch {
    return new TextDecoder("windows-1252").decode(bytes);
  }
}

const SANITIZE = {
  USE_PROFILES: { html: true },
  FORBID_TAGS: ["style", "form", "input", "button", "textarea", "select", "iframe", "object", "embed", "svg", "math"],
  FORBID_ATTR: ["srcset"],
};

/** Sanitised HTML → TipTap JSON with the editor's schema; images lose their metadata. */
export function htmlToContent(html: string): JSONContent {
  const clean = DOMPurify.sanitize(html, SANITIZE)
    // The editor has three heading levels.
    .replace(/<(\/?)h[4-6](?=[\s>])/gi, "<$1h3");
  const json = generateJSON(clean, editorExtensions({ onEscape: () => {} })) as JSONContent;
  const content = sanitizeContent(json);
  return content && content.type === "doc" && (content.content?.length ?? 0) > 0
    ? cleanContentImages(content)
    : structuredClone(EMPTY_CONTENT);
}

/** One paragraph per line (empty lines stay as empty paragraphs). */
export function textToContent(text: string): JSONContent {
  const lines = text.replace(/^﻿/, "").split(/\r\n|\r|\n/);
  while (lines.length > 1 && lines[lines.length - 1]?.trim() === "") lines.pop();
  return {
    type: "doc",
    content: lines.map((line) =>
      line === "" ? { type: "paragraph" } : { type: "paragraph", content: [{ type: "text", text: line.replace(/\t/g, "    ") }] },
    ),
  };
}

export function markdownToHtml(markdown: string): string {
  return new MarkdownIt({ html: false, linkify: true, typographer: false }).render(markdown);
}

// ------------------------------------------------------------ .docx parts

const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

function xml(zip: PizZip, path: string): Document | null {
  const text = zip.file(path)?.asText();
  if (!text) return null;
  const doc = new DOMParser().parseFromString(text, "application/xml");
  return doc.getElementsByTagName("parsererror").length > 0 ? null : doc;
}

function fieldWord(instruction: string): string | null {
  const name = instruction.trim().split(/\s+/)[0]?.toUpperCase();
  if (name === "PAGE") return PAGE_FIELD;
  if (name === "NUMPAGES" || name === "SECTIONPAGES") return PAGES_FIELD;
  return null;
}

/** Text of a header or footer part, fields turned into words. */
export function bandText(part: Document): string {
  const lines: string[] = [];
  for (const p of Array.from(part.getElementsByTagNameNS(W, "p"))) {
    let line = "";
    let instruction: string | null = null; // inside a complex field's code
    let skipping = false; // inside a complex field's cached result
    const walk = (node: Element) => {
      for (const child of Array.from(node.children)) {
        if (child.namespaceURI !== W) continue;
        switch (child.localName) {
          case "fldSimple": {
            const word = fieldWord(child.getAttributeNS(W, "instr") ?? child.getAttribute("w:instr") ?? "");
            if (word) line += word;
            else walk(child);
            break;
          }
          case "fldChar": {
            const type = child.getAttributeNS(W, "fldCharType") ?? child.getAttribute("w:fldCharType");
            if (type === "begin") instruction = "";
            else if (type === "separate") {
              const word = instruction !== null ? fieldWord(instruction) : null;
              if (word) {
                line += word;
                skipping = true;
              }
              instruction = null;
            } else if (type === "end") {
              if (instruction !== null) {
                const word = fieldWord(instruction);
                if (word) line += word;
              }
              instruction = null;
              skipping = false;
            }
            break;
          }
          case "instrText":
            if (instruction !== null) instruction += child.textContent ?? "";
            break;
          case "t":
            if (instruction === null && !skipping) line += child.textContent ?? "";
            break;
          case "tab":
            if (instruction === null && !skipping) line += " ";
            break;
          case "br":
          case "cr":
            if (instruction === null && !skipping) line += "\n";
            break;
          case "drawing":
          case "pict":
          case "txbxContent":
            break;
          default:
            walk(child);
        }
      }
    };
    walk(p);
    lines.push(...line.split("\n").map((l) => l.replace(/\s+/g, " ").trim()));
  }
  return lines.filter((l) => l !== "").join("\n").slice(0, MAX_BAND);
}

/** Header, footer and title of a .docx (default header/footer of the last section). */
export function docxParts(zip: PizZip): { header: string; footer: string; title: string } {
  const out = { header: "", footer: "", title: "" };
  const main = xml(zip, "word/document.xml");
  const rels = xml(zip, "word/_rels/document.xml.rels");
  if (main && rels) {
    const targets = new Map<string, string>();
    for (const rel of Array.from(rels.getElementsByTagName("Relationship"))) {
      const id = rel.getAttribute("Id");
      const target = rel.getAttribute("Target");
      if (id && target && rel.getAttribute("TargetMode") !== "External") targets.set(id, target.replace(/^\/?(word\/)?/, ""));
    }
    for (const kind of ["header", "footer"] as const) {
      const refs = Array.from(main.getElementsByTagNameNS(W, `${kind}Reference`)).filter(
        (r) => (r.getAttributeNS(W, "type") ?? r.getAttribute("w:type")) === "default",
      );
      const id = refs.at(-1)?.getAttributeNS(R, "id") ?? refs.at(-1)?.getAttribute("r:id");
      const target = id ? targets.get(id) : undefined;
      const part = target && !target.includes("..") ? xml(zip, `word/${target}`) : null;
      if (part) out[kind] = bandText(part);
    }
  }
  const core = xml(zip, "docProps/core.xml");
  const title = core?.getElementsByTagNameNS("http://purl.org/dc/elements/1.1/", "title")[0]?.textContent?.trim();
  if (title) out.title = title.slice(0, MAX_TITLE);
  return out;
}

const STYLE_MAP = [
  "p[style-name='Title'] => h1:fresh",
  "p[style-name='Subtitle'] => h2:fresh",
  "p[style-name='Quote'] => blockquote > p:fresh",
  "p[style-name='Intense Quote'] => blockquote > p:fresh",
  "p[style-name='Código'] => pre:separator('\\n')",
  "p[style-name='Code'] => pre:separator('\\n')",
  "u => u",
];

async function docxToHtml(bytes: Uint8Array): Promise<string> {
  // The browser build of mammoth reads `arrayBuffer`, the Node one (tests) `buffer`.
  const arrayBuffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  const input = { arrayBuffer, buffer: bytes } as unknown as Parameters<typeof mammoth.convertToHtml>[0];
  const result = await mammoth.convertToHtml(input, { styleMap: STYLE_MAP, externalFileAccess: false });
  return result.value;
}

const fail = (code: string) => new ApiError({ code });

/**
 * Converts the bytes of a picked file. Throws `ApiError` (import_unsupported,
 * import_too_big, import_damaged). A .docx is refused before anything is
 * unzipped if its zip directory announces too many parts or too many bytes
 * (a "zip bomb" would freeze the web view, worst on a phone).
 */
export async function importBytes(name: string, bytes: Uint8Array): Promise<ImportedDocument> {
  const kind = importKind(name);
  if (!kind) throw fail("import_unsupported");
  if (bytes.byteLength > MAX_IMPORT_BYTES) throw fail("import_too_big");
  const fallbackTitle = titleFromName(name);
  if (kind === "txt") {
    return { kind, title: fallbackTitle, header: "", footer: "", content: textToContent(decodeText(bytes)) };
  }
  if (kind === "md") {
    const markdown = decodeText(bytes).replace(/^﻿/, "");
    return { kind, title: fallbackTitle, header: "", footer: "", content: htmlToContent(markdownToHtml(markdown)) };
  }
  // A .docx is a ZIP; an old .doc renamed or a damaged file is not.
  if (bytes[0] !== 0x50 || bytes[1] !== 0x4b) throw fail("import_damaged");
  let zip: PizZip;
  try {
    zip = new PizZip(bytes);
  } catch {
    throw fail("import_damaged");
  }
  if (zipTooBig(zip)) throw fail("import_too_big");
  let html: string;
  try {
    html = await docxToHtml(bytes);
  } catch {
    throw fail("import_damaged");
  }
  const parts = docxParts(zip);
  return {
    kind,
    title: parts.title || fallbackTitle,
    header: parts.header,
    footer: parts.footer,
    content: htmlToContent(html),
  };
}
