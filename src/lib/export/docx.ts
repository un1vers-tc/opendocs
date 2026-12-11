/**
 * Built-in .docx export of invoices, corrective invoices, quotes and delivery
 * notes. Carries the same content as the PDF (crates/export/src/pdf.rs `view()`
 * and crates/export/typst/factura.typ).
 *
 * Accessibility: Spanish (Spain) as document language, real Heading1/Heading2
 * styles, the lines table has a repeating header row, title and author set in
 * the core properties. Fonts are referenced by name only (never embedded).
 */
import {
  AlignmentType,
  BorderStyle,
  Document as DocxDocument,
  Footer,
  HeadingLevel,
  ImageRun,
  Packer,
  PageNumber,
  Paragraph,
  ShadingType,
  Tab,
  Table,
  TableCell,
  TableLayoutType,
  TableRow,
  TabStopType,
  TextRun,
  WidthType,
} from "docx";
import { DEFAULT_STYLE, type DocKind, type Document, type DocumentStyle, type Unit } from "../api/types";
import { displayDate } from "../dates";
import { formatEuros } from "../money";
import { formatMilli, formatPercent } from "../numbers";
import { fitInside, pngSize } from "../image";

export interface DocxExtras {
  /** Footer text from Ajustes (may be empty). */
  footer: string;
  /** The issuer's logo as PNG bytes, if any. */
  logo?: Uint8Array;
  /** Colour, font and logo position from Ajustes (defaults if absent). */
  style?: DocumentStyle;
}

/** Logo box: about 2 cm high, like the PDF (pixels at 96 per inch). */
const LOGO_MAX = { width: 300, height: 76 };

// Spanish strings of the document content (same wording as the PDF).
const KIND_TITLE: Record<DocKind, string> = {
  factura: "Factura",
  rectificativa: "Factura rectificativa",
  presupuesto: "Presupuesto",
  albaran: "Albarán",
};
const UNIT_LABEL: Record<Unit, string> = { m2: "m²", ml: "ml", h: "h", ud: "ud" };
const TEXT = {
  draftTitle: "(borrador)",
  logoAlt: "Logotipo de",
  number: "Número:",
  issueDate: "Fecha:",
  operationDate: "Fecha de la operación:",
  dueDate: "Vencimiento:",
  nif: "NIF:",
  client: "Cliente",
  detail: "Detalle",
  description: "Descripción",
  quantity: "Cantidad",
  price: "Precio unitario (sin IVA)",
  amount: "Importe",
  base: "Base imponible",
  ivaIsp: "IVA (inversión del sujeto pasivo)",
  iva: "IVA",
  irpf: "Retención IRPF",
  total: "Total",
  payment: "Forma de pago",
  transfer: "Transferencia bancaria a la cuenta (IBAN)",
  notes: "Notas",
  draftFiscal: "BORRADOR — sin validez como factura.",
  draft: "BORRADOR",
  rectifies: "Rectifica la factura",
  page: "Página",
  of: "de",
} as const;

const LANGUAGE = "es-ES";
// Fonts by name only; Word/LibreOffice substitute Liberation Sans / Serif.
const FONTS = { sans: "Arial", serif: "Times New Roman" } as const;
const NBSP = " ";

// A4 in twips (1/20 pt); margins as in the PDF: 2 cm, bottom 2.5 cm.
const PAGE_WIDTH = 11906;
const PAGE_HEIGHT = 16838;
const MARGIN = 1134;
const MARGIN_BOTTOM = 1417;
const CONTENT_WIDTH = PAGE_WIDTH - 2 * MARGIN;
const NUMBER_COLUMN = 1600;
const COLUMNS = [CONTENT_WIDTH - 3 * NUMBER_COLUMN, NUMBER_COLUMN, NUMBER_COLUMN, NUMBER_COLUMN];

/** Characters XML 1.0 does not allow (control codes, lone surrogates, U+FFFE/F). */
const INVALID_XML =
  // eslint-disable-next-line no-control-regex
  /[\u0000-\u0008\u000B\u000C\u000E-\u001F￾￿]|[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

function clean(text: string): string {
  return text.replace(INVALID_XML, "").replace(/\t/g, " ");
}

/** User text as runs; line breaks become `w:br`. XML escaping is done by docx. */
function runs(text: string, options: { bold?: boolean; size?: number; color?: string } = {}): TextRun[] {
  return clean(text)
    .split(/\r\n|\r|\n/)
    .map((line, i) => new TextRun({ ...options, text: line, ...(i > 0 ? { break: 1 } : {}) }));
}

function lines(text: string): string[] {
  return text.split(/\r\n|\r|\n/).filter((line) => line.trim() !== "");
}

function percent(bp: number): string {
  return `${formatPercent(bp)}${NBSP}%`;
}

function addressLines(address: string, postalCode: string, city: string, province: string): string[] {
  let place = [postalCode, city].filter((s) => s !== "").join(" ");
  if (place && province) place = `${place} (${province})`;
  else if (province) place = province;
  return [address, place].filter((s) => s !== "");
}

function heading(text: string, level: 1 | 2): Paragraph {
  // Colour and font come from the heading styles (see `buildDocx`).
  return new Paragraph({
    heading: level === 1 ? HeadingLevel.HEADING_1 : HeadingLevel.HEADING_2,
    children: runs(text),
  });
}

/** `#rrggbb` as the six hex digits Word expects; the default if malformed. */
function accentHex(accent: string): string {
  return /^#[0-9a-fA-F]{6}$/.test(accent) ? accent.slice(1).toUpperCase() : DEFAULT_STYLE.accent.slice(1).toUpperCase();
}

const LOGO_ALIGNMENT = {
  left: AlignmentType.LEFT,
  right: AlignmentType.RIGHT,
  center: AlignmentType.CENTER,
} as const;

/** One paragraph, one line per entry (`w:br` between them). */
function block(entries: string[], first: TextRun[] = []): Paragraph | null {
  const children: TextRun[] = [...first];
  for (const entry of entries) {
    if (children.length > 0) children.push(new TextRun({ break: 1 }));
    children.push(...runs(entry));
  }
  return children.length > 0 ? new Paragraph({ children }) : null;
}

function labelled(label: string, value: string): Paragraph {
  return new Paragraph({ children: [new TextRun({ text: `${label} `, bold: true }), ...runs(value)] });
}

function cell(text: string, column: number, header: boolean, accent: string): TableCell {
  const rule = header
    ? { style: BorderStyle.SINGLE, size: 8, color: accent }
    : { style: BorderStyle.SINGLE, size: 4, color: "8C8C8C" };
  return new TableCell({
    width: { size: COLUMNS[column] ?? NUMBER_COLUMN, type: WidthType.DXA },
    borders: { bottom: rule },
    children: [
      new Paragraph({
        alignment: column === 0 ? AlignmentType.LEFT : AlignmentType.RIGHT,
        children: runs(text, { bold: header }),
      }),
    ],
  });
}

function linesTable(doc: Document, accent: string): Table {
  const header = new TableRow({
    tableHeader: true,
    cantSplit: true,
    children: [TEXT.description, TEXT.quantity, TEXT.price, TEXT.amount].map((t, i) => cell(t, i, true, accent)),
  });
  const rows = doc.lines.map(
    (line) =>
      new TableRow({
        cantSplit: true,
        children: [
          line.description,
          `${formatMilli(line.quantity_milli)}${NBSP}${UNIT_LABEL[line.unit]}`,
          formatEuros(line.unit_price_cents),
          formatEuros(line.amount_cents),
        ].map((t, i) => cell(t, i, false, accent)),
      }),
  );
  const none = { style: BorderStyle.NONE, size: 0, color: "FFFFFF" };
  return new Table({
    width: { size: CONTENT_WIDTH, type: WidthType.DXA },
    columnWidths: COLUMNS,
    layout: TableLayoutType.FIXED,
    margins: { top: 80, bottom: 80, left: 100, right: 100 },
    borders: { top: none, left: none, right: none, insideVertical: none, bottom: none, insideHorizontal: none },
    rows: [header, ...rows],
  });
}

/** Totals: label at the middle of the page, amount on a right tab stop. */
function totalLine(label: string, value: string, strong = false): Paragraph {
  return new Paragraph({
    indent: { left: Math.round(CONTENT_WIDTH / 2) },
    tabStops: [{ type: TabStopType.RIGHT, position: CONTENT_WIDTH }],
    keepNext: !strong, // keeps the totals together with the Total line
    children: [new TextRun({ text: label, bold: strong }), new TextRun({ children: [new Tab(), value], bold: strong })],
  });
}

/** Builds the .docx of `doc` (same content as its PDF). */
export async function buildDocx(doc: Document, extras: DocxExtras): Promise<Uint8Array> {
  const style = extras.style ?? DEFAULT_STYLE;
  const accent = accentHex(style.accent);
  const font = FONTS[style.font] ?? FONTS.sans;
  const kind = KIND_TITLE[doc.kind];
  const fiscal = doc.kind === "factura" || doc.kind === "rectificativa";
  const draft = doc.status === "borrador";
  const number = doc.display_number ?? "";
  const title = number ? `${kind} ${number}` : `${kind} ${TEXT.draftTitle}`;

  const issuer = doc.issuer;
  const issuerName = issuer?.legal_name ?? "";
  const issuerLines = issuer
    ? [
        ...(issuer.nif ? [`${TEXT.nif} ${issuer.nif}`] : []),
        ...addressLines(issuer.address, issuer.postal_code, issuer.city, issuer.province),
        issuer.phone,
        issuer.email,
      ].filter((s) => s !== "")
    : [];

  const client = doc.client;
  const clientLines = client
    ? [
        ...(client.nif ? [`${TEXT.nif} ${client.nif}`] : []),
        ...addressLines(client.address, client.postal_code, client.city, client.province),
        ...(client.country && client.country !== "ES" ? [client.country] : []),
      ]
    : [];

  const legalAll = lines(doc.legal_text);
  const isRectifies = (l: string) => doc.kind === "rectificativa" && l.startsWith(TEXT.rectifies);
  const rectifies = legalAll.filter(isRectifies).join(" ");
  const legal = legalAll.filter((l) => !isRectifies(l));

  const body: (Paragraph | Table)[] = [];
  body.push(heading(kind, 1));
  if (draft) {
    body.push(new Paragraph({ children: runs(fiscal ? TEXT.draftFiscal : TEXT.draft, { bold: true }) }));
  }
  if (number) body.push(labelled(TEXT.number, number));
  if (doc.issue_date) body.push(labelled(TEXT.issueDate, displayDate(doc.issue_date)));
  if (doc.operation_date && doc.operation_date !== doc.issue_date) {
    body.push(labelled(TEXT.operationDate, displayDate(doc.operation_date)));
  }
  if (doc.due_date) body.push(labelled(TEXT.dueDate, displayDate(doc.due_date)));

  const logoSize = extras.logo ? pngSize(extras.logo) : null;
  if (extras.logo && logoSize) {
    const size = fitInside(logoSize.width, logoSize.height, LOGO_MAX.width, LOGO_MAX.height);
    const alt = clean(`${TEXT.logoAlt} ${issuerName}`.trim());
    body.push(
      new Paragraph({ children: [] }),
      new Paragraph({
        alignment: LOGO_ALIGNMENT[style.logo_position] ?? AlignmentType.LEFT,
        children: [
          new ImageRun({
            type: "png",
            data: extras.logo,
            transformation: size,
            altText: { name: alt, description: alt, title: alt },
          }),
        ],
      }),
    );
  }

  const issuerBlock = block(issuerLines, issuerName ? runs(issuerName, { bold: true, size: 26 }) : []);
  if (issuerBlock) body.push(new Paragraph({ children: [] }), issuerBlock);

  body.push(heading(TEXT.client, 2));
  const clientBlock = block(clientLines, client?.name ? runs(client.name, { bold: true }) : []);
  if (clientBlock) body.push(clientBlock);

  if (rectifies) {
    body.push(
      new Paragraph({
        shading: { type: ShadingType.CLEAR, fill: "F0F0F0", color: "auto" },
        spacing: { before: 200, after: 200 },
        children: runs(rectifies),
      }),
    );
  }

  body.push(heading(TEXT.detail, 2), linesTable(doc, accent), new Paragraph({ children: [] }));

  body.push(totalLine(TEXT.base, formatEuros(doc.base_cents)));
  body.push(
    totalLine(
      doc.iva_mode === "isp" ? TEXT.ivaIsp : `${TEXT.iva} (${percent(doc.iva_bp)})`,
      formatEuros(doc.iva_cents),
    ),
  );
  if (doc.irpf_bp > 0) {
    body.push(totalLine(`${TEXT.irpf} (${percent(doc.irpf_bp)})`, formatEuros(-doc.irpf_cents)));
  }
  body.push(totalLine(TEXT.total, formatEuros(doc.total_cents), true));

  if (legal.length > 0) {
    body.push(new Paragraph({ children: [] }));
    for (const line of legal) body.push(new Paragraph({ children: runs(line) }));
  }

  if (doc.kind === "factura" && issuer?.iban) {
    body.push(heading(TEXT.payment, 2), new Paragraph({ children: runs(`${TEXT.transfer} ${issuer.iban}`) }));
  }

  if (doc.notes.trim() !== "") {
    body.push(heading(TEXT.notes, 2), new Paragraph({ children: runs(doc.notes) }));
  }

  const small = { size: 16, color: "505050" };
  const footer = new Footer({
    children: [
      new Paragraph({
        tabStops: [{ type: TabStopType.RIGHT, position: CONTENT_WIDTH }],
        children: [
          ...(extras.footer ? runs(extras.footer, small) : []),
          new TextRun({
            ...small,
            children: [new Tab(), `${TEXT.page} `, PageNumber.CURRENT, ` ${TEXT.of} `, PageNumber.TOTAL_PAGES],
          }),
        ],
      }),
    ],
  });

  const file = new DocxDocument({
    title: clean(title),
    creator: clean(issuerName),
    lastModifiedBy: clean(issuerName),
    theme: { fonts: { headings: font, body: font } },
    styles: {
      default: {
        document: {
          run: { font, size: 20, language: { value: LANGUAGE } },
          paragraph: { spacing: { after: 60 } },
        },
        heading1: {
          run: { font, size: 36, bold: true, color: accent },
          paragraph: { spacing: { before: 0, after: 160 }, keepNext: true, outlineLevel: 0 },
        },
        heading2: {
          run: { font, size: 24, bold: true, color: accent },
          paragraph: { spacing: { before: 240, after: 80 }, keepNext: true, outlineLevel: 1 },
        },
      },
    },
    sections: [
      {
        properties: {
          page: {
            size: { width: PAGE_WIDTH, height: PAGE_HEIGHT },
            margin: { top: MARGIN, right: MARGIN, bottom: MARGIN_BOTTOM, left: MARGIN },
          },
        },
        footers: { default: footer },
        children: body,
      },
    ],
  });
  return Packer.pack(file, "uint8array");
}
