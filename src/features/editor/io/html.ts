/**
 * Standalone HTML export of editor documents: one file, `lang="es"`, the
 * title, real headings, tables with `<thead>` and `scope`, images embedded
 * with their alternative text. Its Content-Security-Policy lets it load
 * nothing from the network. Page numbers mean nothing on a web page, so
 * header and footer lines with `{página}` / `{páginas}` are left out.
 */
import type { JSONContent } from "@tiptap/core";
import type { OdocDocument } from "../odoc";
import { fontById, fontOf } from "../setup";
import { cleanText, documentStyle, safeHref, sizePt, textOf } from "./docx";
import { bandLines, hasFields } from "./fields";
import { cleanImageSrc } from "./images";

const ESCAPES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const escapeHtml = (text: string): string => cleanText(text).replace(/[&<>"']/g, (c) => ESCAPES[c] ?? c);

const ALIGNS = new Set(["left", "center", "right", "justify"]);
const INDENT_CM = 1.27;
const MAX_DEPTH = 8;

const num = (value: unknown): number | null => {
  const n = typeof value === "string" ? parseFloat(value) : value;
  return typeof n === "number" && Number.isFinite(n) ? n : null;
};

function blockStyle(node: JSONContent): string {
  const styles: string[] = [];
  const align = node.attrs?.textAlign;
  if (typeof align === "string" && ALIGNS.has(align)) styles.push(`text-align: ${align}`);
  const spacing = num(node.attrs?.lineHeight);
  if (spacing) styles.push(`line-height: ${Math.min(3, Math.max(0.8, spacing))}`);
  const indent = Math.min(8, Math.max(0, Math.round(num(node.attrs?.indent) ?? 0)));
  if (indent > 0) styles.push(`margin-left: ${(indent * INDENT_CM).toFixed(2)}cm`);
  return styles.length > 0 ? ` style="${styles.join("; ")}"` : "";
}

function inline(nodes: JSONContent[] | undefined): string {
  let out = "";
  for (const node of nodes ?? []) {
    if (node.type === "hardBreak") {
      out += "<br>";
      continue;
    }
    if (node.type !== "text") {
      out += inline(node.content);
      continue;
    }
    let html = escapeHtml(node.text ?? "");
    for (const mark of node.marks ?? []) {
      switch (mark.type) {
        case "bold":
          html = `<strong>${html}</strong>`;
          break;
        case "italic":
          html = `<em>${html}</em>`;
          break;
        case "underline":
          html = `<u>${html}</u>`;
          break;
        case "strike":
          html = `<s>${html}</s>`;
          break;
        case "code":
          html = `<code>${html}</code>`;
          break;
        case "link": {
          const href = safeHref(mark.attrs?.href);
          if (href) html = `<a href="${escapeHtml(href)}" rel="noopener noreferrer">${html}</a>`;
          break;
        }
        case "textStyle": {
          const styles: string[] = [];
          const family = mark.attrs?.fontFamily;
          if (typeof family === "string" && family) styles.push(`font-family: ${fontOf(family).stack}`);
          const size = sizePt(mark.attrs?.fontSize);
          if (size) styles.push(`font-size: ${size}pt`);
          if (styles.length > 0) html = `<span style="${escapeHtml(styles.join("; "))}">${html}</span>`;
          break;
        }
      }
    }
    out += html;
  }
  return out;
}

function table(node: JSONContent, depth: number): string {
  const rows = (node.content ?? []).filter((r) => r.type === "tableRow");
  let headerRows = 0;
  while (
    headerRows < rows.length - 1 &&
    (rows[headerRows]?.content ?? []).length > 0 &&
    (rows[headerRows]?.content ?? []).every((c) => c.type === "tableHeader")
  ) {
    headerRows++;
  }
  const row = (r: JSONContent, inHead: boolean) =>
    `<tr>${(r.content ?? [])
      .map((cell) => {
        const th = cell.type === "tableHeader";
        const tag = th ? "th" : "td";
        const scope = th ? ` scope="${inHead ? "col" : "row"}"` : "";
        const colspan = Math.max(1, Math.round(num(cell.attrs?.colspan) ?? 1));
        const rowspan = Math.max(1, Math.round(num(cell.attrs?.rowspan) ?? 1));
        const spans = `${colspan > 1 ? ` colspan="${colspan}"` : ""}${rowspan > 1 ? ` rowspan="${rowspan}"` : ""}`;
        return `<${tag}${scope}${spans}>${blocks(cell.content ?? [], depth + 1)}</${tag}>`;
      })
      .join("")}</tr>`;
  const head = rows.slice(0, headerRows).map((r) => row(r, true)).join("\n");
  const body = rows.slice(headerRows).map((r) => row(r, false)).join("\n");
  return `<table>${head ? `\n<thead>\n${head}\n</thead>` : ""}\n<tbody>\n${body}\n</tbody>\n</table>`;
}

function block(node: JSONContent, depth: number): string {
  const nested = ["bulletList", "orderedList", "blockquote", "table"].includes(node.type ?? "");
  if (nested && depth >= MAX_DEPTH) {
    return textOf(node)
      .split("\n")
      .map((line) => `<p>${escapeHtml(line)}</p>`)
      .join("\n");
  }
  switch (node.type) {
    case "paragraph": {
      const content = inline(node.content);
      return `<p${blockStyle(node)}>${content || "<br>"}</p>`;
    }
    case "heading": {
      const level = Math.min(3, Math.max(1, Math.round(num(node.attrs?.level) ?? 1)));
      return `<h${level}${blockStyle(node)}>${inline(node.content)}</h${level}>`;
    }
    case "bulletList":
    case "orderedList": {
      const ordered = node.type === "orderedList";
      const start = Math.round(num(node.attrs?.start) ?? 1);
      const tag = ordered ? "ol" : "ul";
      const items = (node.content ?? []).map((item) => `<li>${blocks(item.content ?? [], depth + 1)}</li>`).join("\n");
      return `<${tag}${ordered && start !== 1 ? ` start="${start}"` : ""}>\n${items}\n</${tag}>`;
    }
    case "blockquote":
      return `<blockquote>\n${blocks(node.content ?? [], depth + 1)}\n</blockquote>`;
    case "codeBlock":
      return `<pre><code>${escapeHtml(textOf(node))}</code></pre>`;
    case "horizontalRule":
      return "<hr>";
    case "image": {
      const alt = String(node.attrs?.alt ?? "");
      const src = cleanImageSrc(node.attrs?.src); // without photo metadata
      if (!src) return alt ? `<p>[${escapeHtml(alt)}]</p>` : "";
      const width = num(node.attrs?.width);
      return `<p><img src="${escapeHtml(src)}" alt="${escapeHtml(alt)}"${width ? ` width="${Math.round(width)}"` : ""}></p>`;
    }
    case "table":
      return table(node, depth);
    default:
      return node.content ? blocks(node.content, depth) : "";
  }
}

function blocks(nodes: JSONContent[], depth: number): string {
  return nodes
    .map((n) => block(n, depth))
    .filter((s) => s !== "")
    .join("\n");
}

function band(text: string, tag: "header" | "footer"): string {
  const lines = bandLines(text).filter((line) => !hasFields(line));
  return lines.length > 0 ? `<${tag}>\n${lines.map((l) => `<p>${escapeHtml(l)}</p>`).join("\n")}\n</${tag}>\n` : "";
}

/**
 * Fixed colours, light and dark (system colours such as GrayText are too pale
 * in some browsers): text ≥ 7:1, header and footer ≥ 4.5:1, lines ≥ 3:1.
 */
const STYLE = `
:root { color-scheme: light dark; --text: #1a1a1a; --page: #ffffff; --muted: #4d4d4d; --line: #767676; --link: #0b57d0; }
@media (prefers-color-scheme: dark) {
  :root { --text: #f0f0f0; --page: #121212; --muted: #c4c4c4; --line: #8f8f8f; --link: #a8c7fa; }
}
body { max-width: 48rem; margin: 2rem auto; padding: 0 1rem; color: var(--text); background: var(--page); }
header, footer { color: var(--muted); font-size: 0.9em; text-align: center; }
header { border-bottom: 1px solid var(--line); margin-bottom: 1.5rem; }
footer { border-top: 1px solid var(--line); margin-top: 1.5rem; }
h1, h2, h3 { font-weight: bold; text-align: left; }
h1 { font-size: 1.5em; } h2 { font-size: 1.25em; } h3 { font-size: 1.1em; }
table { border-collapse: collapse; width: 100%; margin: 1em 0; }
th, td { border: 1px solid var(--line); padding: 0.3em 0.5em; text-align: left; vertical-align: top; }
th p, td p { margin: 0; }
img { max-width: 100%; height: auto; }
blockquote { margin-left: 1.27cm; font-style: italic; }
pre { background: rgba(127, 127, 127, 0.12); padding: 0.6em; overflow-x: auto; white-space: pre-wrap; }
code, pre { font-family: "Liberation Mono", "Courier New", Courier, monospace; }
a { color: var(--link); }
@media print { body { max-width: none; margin: 0; } }
`;

/** The document style (font, size, line spacing, paragraph alignment) as CSS. */
function styleCss(doc: OdocDocument): string {
  const style = documentStyle(doc.style);
  const body = `body { font-family: ${fontById(style.font).stack}; font-size: ${style.size_pt}pt; line-height: ${style.lineHeight}; }`;
  return style.align === "justify" ? `${body}\nmain p { text-align: justify; }\n` : `${body}\n`;
}

/** The standalone HTML page of an editor document. */
export function buildHtml(doc: OdocDocument): string {
  const title = doc.title.trim() || "Documento";
  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
<meta name="generator" content="opendocx">
<title>${escapeHtml(title)}</title>
<style>${STYLE}${styleCss(doc)}</style>
</head>
<body>
${band(doc.header, "header")}<main>
${blocks(doc.content.content ?? [], 0)}
</main>
${band(doc.footer, "footer")}</body>
</html>
`;
}
