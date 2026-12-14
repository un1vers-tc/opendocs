/**
 * .docx / .dotx export of editor documents (TipTap JSON in a `.odoc`).
 *
 * Accessibility: Spanish (Spain) as document language, real Heading 1–3
 * styles, tables whose leading header rows repeat on every page, alternative
 * text on every image, the title in the core properties. Header and footer
 * carry Word's PAGE and NUMPAGES fields where `{página}` / `{páginas}` are.
 * Fonts are referenced by name only (never embedded; Arial falls back to
 * Liberation Sans in LibreOffice).
 */
import type { JSONContent } from "@tiptap/core";
import {
  AlignmentType,
  BorderStyle,
  Document as DocxDocument,
  ExternalHyperlink,
  Footer,
  Header,
  HeadingLevel,
  ImageRun,
  LevelFormat,
  LineRuleType,
  Packer,
  PageNumber,
  PageOrientation,
  Paragraph,
  Table,
  TableCell,
  TableLayoutType,
  TableRow,
  TextRun,
  WidthType,
  type IRunOptions,
  type ParagraphChild,
} from "docx";
import { toDotx } from "../../../lib/export/template";
import type { OdocDocument } from "../odoc";
import { DEFAULT_STYLE, type DocStyle } from "../odoc";
import { fontById, fontOf } from "../setup";
import { bandLines, splitFields } from "./fields";
import { decodeDataImage, displaySize } from "./images";

const LANGUAGE = "es-ES";
const TWIPS_PER_MM = 1440 / 25.4;
/** A4 in twips. */
const A4 = { width: 11906, height: 16838 } as const;
/** One indent step (1.27 cm), as the editor's. */
const INDENT_STEP = 720;
const TWIPS_PER_PX = 15;
const MONO = "Courier New";
const HEADINGS = [HeadingLevel.HEADING_1, HeadingLevel.HEADING_2, HeadingLevel.HEADING_3] as const;
const ALIGN = {
  left: AlignmentType.LEFT,
  center: AlignmentType.CENTER,
  right: AlignmentType.RIGHT,
  justify: AlignmentType.JUSTIFIED,
} as const;
const BULLETS = ["•", "◦", "▪"];

/** Characters XML 1.0 does not allow (control codes, lone surrogates, U+FFFE/F). */
const INVALID_XML =
  // eslint-disable-next-line no-control-regex
  /[\u0000-\u0008\u000B\u000C\u000E-\u001F￾￿]|[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

export function cleanText(text: string): string {
  return text.replace(INVALID_XML, "").replace(/\t/g, " ");
}

/** Web and mail links only (no `javascript:`, `file:`…). */
export function safeHref(href: unknown): string | null {
  if (typeof href !== "string") return null;
  const trimmed = href.trim();
  return /^(https?:|mailto:)/i.test(trimmed) ? trimmed : null;
}

/** Points from a CSS size such as "12pt" or "16px". */
export function sizePt(value: unknown): number | null {
  if (typeof value !== "string") return null;
  const match = /^\s*(\d+(?:\.\d+)?)\s*(pt|px)?\s*$/i.exec(value);
  if (!match?.[1]) return null;
  const n = Number(match[1]) * (match[2]?.toLowerCase() === "px" ? 0.75 : 1);
  return Number.isFinite(n) ? Math.min(200, Math.max(4, n)) : null;
}

const attr = (node: JSONContent, key: string): unknown => node.attrs?.[key];
const num = (value: unknown): number | null => {
  const n = typeof value === "string" ? parseFloat(value) : value;
  return typeof n === "number" && Number.isFinite(n) ? n : null;
};

/** Plain text of a node (code blocks, too-deep content). */
export function textOf(node: JSONContent): string {
  if (node.type === "text") return node.text ?? "";
  if (node.type === "hardBreak") return "\n";
  return (node.content ?? []).map(textOf).join("");
}

interface ListRef {
  reference: string;
  level: number;
  instance: number;
}

interface Context {
  contentWidth: number;
  /** Ordered-list start values in use (one numbering definition each). */
  starts: Set<number>;
  nextInstance: number;
  /** Style of the paragraphs being written (quotes). */
  style?: string;
  /** Extra left indent (twips) of paragraphs inside lists. */
  indent: number;
}

function runs(nodes: JSONContent[] | undefined, base: IRunOptions = {}): ParagraphChild[] {
  const out: ParagraphChild[] = [];
  for (const node of nodes ?? []) {
    if (node.type === "hardBreak") {
      out.push(new TextRun({ ...base, break: 1 }));
      continue;
    }
    if (node.type !== "text" || !node.text) {
      if (node.content) out.push(...runs(node.content, base));
      continue;
    }
    const options: { -readonly [K in keyof IRunOptions]: IRunOptions[K] } = { ...base };
    let href: string | null = null;
    for (const mark of node.marks ?? []) {
      switch (mark.type) {
        case "bold":
          options.bold = true;
          break;
        case "italic":
          options.italics = true;
          break;
        case "underline":
          options.underline = {};
          break;
        case "strike":
          options.strike = true;
          break;
        case "code":
          options.font = MONO;
          break;
        case "link":
          href = safeHref(mark.attrs?.href);
          break;
        case "textStyle": {
          const family = mark.attrs?.fontFamily;
          if (typeof family === "string" && family) options.font = fontOf(family).label;
          const size = sizePt(mark.attrs?.fontSize);
          if (size) options.size = Math.round(size * 2);
          break;
        }
      }
    }
    const run = new TextRun({ ...options, text: cleanText(node.text) });
    out.push(
      href
        ? new ExternalHyperlink({ link: href, children: [new TextRun({ ...options, text: cleanText(node.text), style: "Hyperlink" })] })
        : run,
    );
  }
  return out;
}

function paragraphLayout(node: JSONContent, ctx: Context) {
  const align = attr(node, "textAlign");
  const spacing = num(attr(node, "lineHeight"));
  const indent = Math.min(8, Math.max(0, Math.round(num(attr(node, "indent")) ?? 0)));
  const left = indent * INDENT_STEP + ctx.indent;
  return {
    ...(typeof align === "string" && align in ALIGN ? { alignment: ALIGN[align as keyof typeof ALIGN] } : {}),
    ...(spacing ? { spacing: { line: Math.round(240 * Math.min(3, Math.max(0.8, spacing))), lineRule: LineRuleType.AUTO } } : {}),
    ...(left > 0 ? { indent: { left } } : {}),
    ...(ctx.style ? { style: ctx.style } : {}),
  };
}

function image(node: JSONContent, ctx: Context): Paragraph {
  const alt = cleanText(String(attr(node, "alt") ?? "")).trim();
  const picture = decodeDataImage(attr(node, "src"));
  if (!picture || picture.type === "webp") {
    // Word cannot show WebP: its description stays in the text.
    return new Paragraph({ children: alt ? [new TextRun({ text: `[${alt}]` })] : [] });
  }
  const size = displaySize(picture, num(attr(node, "width")), Math.floor((ctx.contentWidth - ctx.indent) / TWIPS_PER_PX));
  return new Paragraph({
    ...(ctx.indent > 0 ? { indent: { left: ctx.indent } } : {}),
    children: [
      new ImageRun({
        type: picture.type,
        data: picture.bytes,
        transformation: size,
        // No alternative text: marked decorative, as Word's «Marcar como decorativa».
        ...(alt ? { altText: { name: alt, description: alt, title: alt } } : { decorative: true }),
      }),
    ],
  });
}

function table(node: JSONContent, ctx: Context, depth: number): Table | Paragraph[] {
  const rows = (node.content ?? []).filter((r) => r.type === "tableRow" && (r.content?.length ?? 0) > 0);
  if (rows.length === 0) return [];
  const span = (cell: JSONContent, key: string) => Math.max(1, Math.round(num(attr(cell, key)) ?? 1));
  const columns = Math.max(1, ...rows.map((r) => (r.content ?? []).reduce((sum, c) => sum + span(c, "colspan"), 0)));
  const width = ctx.contentWidth - ctx.indent;
  const columnWidth = Math.floor(width / columns);
  let header = true;
  const inner: Context = { ...ctx, indent: 0, style: undefined };
  const docxRows = rows.map((row, y) => {
    const isHeader = header && (row.content ?? []).every((c) => c.type === "tableHeader") && y < rows.length - 1;
    if (!isHeader) header = false;
    return new TableRow({
      // Written only when true: some readers (mammoth) take `w:val="off"` as a header too.
      ...(isHeader ? { tableHeader: true, cantSplit: true } : {}),
      children: (row.content ?? []).map((cell) => {
        const colspan = Math.min(columns, span(cell, "colspan"));
        const children = blocks(cell.content ?? [], { ...inner, contentWidth: columnWidth * colspan }, depth + 1, null, cell.type === "tableHeader");
        return new TableCell({
          columnSpan: colspan,
          rowSpan: Math.min(rows.length - y, span(cell, "rowspan")),
          width: { size: columnWidth * colspan, type: WidthType.DXA },
          children: children.length > 0 ? children : [new Paragraph({})],
        });
      }),
    });
  });
  const line = { style: BorderStyle.SINGLE, size: 4, color: "808080" };
  return new Table({
    width: { size: columnWidth * columns, type: WidthType.DXA },
    columnWidths: Array.from({ length: columns }, () => columnWidth),
    layout: TableLayoutType.FIXED,
    ...(ctx.indent > 0 ? { indent: { size: ctx.indent, type: WidthType.DXA } } : {}),
    borders: { top: line, bottom: line, left: line, right: line, insideHorizontal: line, insideVertical: line },
    rows: docxRows,
  });
}

/** Too deep to nest further: the text as plain paragraphs. */
const MAX_DEPTH = 8;

function blocks(
  nodes: JSONContent[],
  ctx: Context,
  depth: number,
  list: ListRef | null,
  bold = false,
): (Paragraph | Table)[] {
  const out: (Paragraph | Table)[] = [];
  let numbered = false; // only the first paragraph of a list item carries the number
  const base: IRunOptions = bold ? { bold: true } : {};
  for (const node of nodes) {
    const nested = node.type === "bulletList" || node.type === "orderedList" || node.type === "blockquote" || node.type === "table";
    if (nested && depth >= MAX_DEPTH) {
      for (const line of textOf(node).split("\n")) out.push(new Paragraph({ children: [new TextRun(cleanText(line))] }));
      continue;
    }
    switch (node.type) {
      case "paragraph":
      case "heading": {
        const level = Math.min(3, Math.max(1, Math.round(num(attr(node, "level")) ?? 1)));
        const layout = paragraphLayout(node, ctx);
        const numbering = list && !numbered ? { numbering: list } : {};
        if (list && !numbered) {
          numbered = true;
          delete (layout as { indent?: unknown }).indent; // the list level sets it
        }
        out.push(
          new Paragraph({
            ...layout,
            ...numbering,
            ...(node.type === "heading" ? { heading: HEADINGS[level - 1] } : {}),
            children: runs(node.content, base),
          }),
        );
        break;
      }
      case "bulletList":
      case "orderedList": {
        const ordered = node.type === "orderedList";
        const start = Math.max(0, Math.round(num(attr(node, "start")) ?? 1));
        if (ordered) ctx.starts.add(start);
        const reference = ordered ? `numeros-${start}` : "vinetas";
        const sameKind = list?.reference === reference;
        const level = list ? Math.min(8, list.level + 1) : 0;
        const ref: ListRef = { reference, level, instance: sameKind && list ? list.instance : ctx.nextInstance++ };
        for (const item of node.content ?? []) {
          out.push(
            ...blocks(item.content ?? [], { ...ctx, indent: (level + 1) * INDENT_STEP }, depth + 1, ref, bold),
          );
        }
        break;
      }
      case "blockquote":
        out.push(...blocks(node.content ?? [], { ...ctx, style: "Quote" }, depth + 1, null, bold));
        break;
      case "codeBlock":
        for (const line of textOf(node).split("\n")) {
          out.push(new Paragraph({ style: "Code", ...(ctx.indent ? { indent: { left: ctx.indent } } : {}), children: [new TextRun(cleanText(line))] }));
        }
        break;
      case "horizontalRule":
        out.push(new Paragraph({ border: { bottom: { style: BorderStyle.SINGLE, size: 6, color: "808080", space: 1 } }, children: [] }));
        break;
      case "image":
        out.push(image(node, ctx));
        break;
      case "table": {
        const t = table(node, ctx, depth);
        if (Array.isArray(t)) out.push(...t);
        else out.push(t, new Paragraph({}));
        break;
      }
      default:
        if (node.content) out.push(...blocks(node.content, ctx, depth, list, bold));
    }
  }
  return out;
}

function band(text: string): Paragraph[] {
  const small = { size: 18, color: "505050" };
  return bandLines(text).map(
    (line) =>
      new Paragraph({
        alignment: AlignmentType.CENTER,
        children: splitFields(cleanText(line)).map((part) =>
          "field" in part
            ? new TextRun({ ...small, children: [part.field === "page" ? PageNumber.CURRENT : PageNumber.TOTAL_PAGES] })
            : new TextRun({ ...small, text: part.text }),
        ),
      }),
  );
}

function numberingConfig(starts: Set<number>) {
  const levels = (format: "bullet" | "decimal", start = 1) =>
    Array.from({ length: 9 }, (_, level) => ({
      level,
      format: format === "bullet" ? LevelFormat.BULLET : LevelFormat.DECIMAL,
      text: format === "bullet" ? (BULLETS[level % BULLETS.length] ?? "•") : `%${level + 1}.`,
      start: level === 0 ? start : 1,
      alignment: AlignmentType.LEFT,
      style: { paragraph: { indent: { left: (level + 1) * INDENT_STEP, hanging: 360 } } },
    }));
  return [
    { reference: "vinetas", levels: levels("bullet") },
    ...[...starts].map((start) => ({ reference: `numeros-${start}`, levels: levels("decimal", start) })),
  ];
}

/** The document style with safe values (older files may lack it). */
export function documentStyle(style: Partial<DocStyle> | undefined): DocStyle & { lineHeight: number } {
  const s = { ...DEFAULT_STYLE, ...(style ?? {}) };
  const size = Number.isFinite(s.size_pt) ? Math.min(96, Math.max(6, s.size_pt)) : DEFAULT_STYLE.size_pt;
  const lineHeight = Number.parseFloat(s.line_height);
  return {
    font: s.font === "serif" || s.font === "mono" ? s.font : "sans",
    size_pt: size,
    line_height: s.line_height,
    lineHeight: Number.isFinite(lineHeight) ? Math.min(3, Math.max(0.8, lineHeight)) : 1.15,
    align: s.align === "justify" ? "justify" : "left",
  };
}

const mm = (value: number) => Math.round(Math.min(100, Math.max(0, value)) * TWIPS_PER_MM);

/** The .docx of an editor document. */
export async function buildDocx(doc: OdocDocument): Promise<Uint8Array> {
  const margins = doc.page.margins;
  const landscape = doc.page.orientation === "landscape";
  const pageWidth = landscape ? A4.height : A4.width;
  const contentWidth = Math.max(1440, pageWidth - mm(margins.left) - mm(margins.right));
  const ctx: Context = { contentWidth, starts: new Set(), nextInstance: 1, indent: 0 };
  const body = blocks(doc.content.content ?? [], ctx, 0, null);
  if (body.length === 0) body.push(new Paragraph({}));
  const title = cleanText(doc.title.trim()) || "Documento";
  const style = documentStyle(doc.style);
  // Named, never embedded: Arial / Times New Roman / Courier New when installed,
  // their metric-compatible Liberation fonts otherwise (LibreOffice maps them).
  const font = fontById(style.font).label;
  const size = Math.round(style.size_pt * 2); // half-points
  const line = Math.round(240 * style.lineHeight);
  // Headings: bold, left unless their own alignment says otherwise, sized from the text.
  const heading = (ratio: number, outlineLevel: number) => ({
    run: { font, size: Math.round(size * ratio), bold: true, color: "000000" },
    paragraph: { alignment: AlignmentType.LEFT, spacing: { before: 240, after: 120 }, keepNext: true, outlineLevel },
  });

  const file = new DocxDocument({
    title,
    creator: "",
    lastModifiedBy: "",
    theme: { fonts: { headings: font, body: font } },
    numbering: { config: numberingConfig(ctx.starts) },
    styles: {
      default: {
        document: {
          run: { font, size, language: { value: LANGUAGE } },
          paragraph: {
            alignment: style.align === "justify" ? AlignmentType.JUSTIFIED : AlignmentType.LEFT,
            spacing: { after: 120, line, lineRule: LineRuleType.AUTO },
          },
        },
        heading1: heading(1.5, 0),
        heading2: heading(1.25, 1),
        heading3: heading(1.1, 2),
      },
      paragraphStyles: [
        {
          id: "Quote",
          name: "Quote",
          basedOn: "Normal",
          next: "Normal",
          quickFormat: true,
          run: { italics: true },
          paragraph: { indent: { left: INDENT_STEP } },
        },
        {
          id: "Code",
          name: "Código",
          basedOn: "Normal",
          quickFormat: true,
          run: { font: MONO, size: Math.round(size * 0.85) },
          paragraph: { alignment: AlignmentType.LEFT, spacing: { after: 0, line: 240, lineRule: LineRuleType.AUTO } },
        },
      ],
    },
    sections: [
      {
        properties: {
          page: {
            size: {
              width: A4.width,
              height: A4.height,
              orientation: landscape ? PageOrientation.LANDSCAPE : PageOrientation.PORTRAIT,
            },
            margin: { top: mm(margins.top), right: mm(margins.right), bottom: mm(margins.bottom), left: mm(margins.left) },
          },
        },
        headers: { default: new Header({ children: band(doc.header) }) },
        footers: { default: new Footer({ children: band(doc.footer) }) },
        children: body,
      },
    ],
  });
  return Packer.pack(file, "uint8array");
}

/** The same document as a Word template (.dotx). */
export async function buildDotx(doc: OdocDocument): Promise<Uint8Array> {
  return toDotx(await buildDocx(doc));
}
