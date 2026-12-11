/**
 * The example Word template: the built-in layout (src/lib/export/docx.ts)
 * with tags instead of data. The user downloads it as .dotx, changes it in
 * Word or LibreOffice and imports it back (docs/PLANTILLAS.md).
 *
 * Accessibility as in the built-in .docx: Spanish (Spain), real Heading1 and
 * Heading2 styles, the lines table has a repeating header row, title set.
 */
import {
  AlignmentType,
  BorderStyle,
  Document as DocxDocument,
  Footer,
  HeadingLevel,
  Packer,
  PageNumber,
  Paragraph,
  Tab,
  Table,
  TableCell,
  TableLayoutType,
  TableRow,
  TabStopType,
  TextRun,
  WidthType,
} from "docx";

const LANGUAGE = "es-ES";
const FONT = "Arial"; // by name only; Word/LibreOffice substitute Liberation Sans
const PAGE_WIDTH = 11906;
const PAGE_HEIGHT = 16838;
const MARGIN = 1134;
const MARGIN_BOTTOM = 1417;
const CONTENT_WIDTH = PAGE_WIDTH - 2 * MARGIN;
const NUMBER_COLUMN = 1600;
const COLUMNS = [CONTENT_WIDTH - 3 * NUMBER_COLUMN, NUMBER_COLUMN, NUMBER_COLUMN, NUMBER_COLUMN];

function text(value: string, bold = false): Paragraph {
  return new Paragraph({ children: [new TextRun({ text: value, bold })] });
}

function labelled(label: string, value: string): Paragraph {
  return new Paragraph({ children: [new TextRun({ text: `${label} `, bold: true }), new TextRun(value)] });
}

function heading(value: string, level: 1 | 2): Paragraph {
  return new Paragraph({
    heading: level === 1 ? HeadingLevel.HEADING_1 : HeadingLevel.HEADING_2,
    children: [new TextRun(value)],
  });
}

function cell(value: string, column: number, header: boolean): TableCell {
  const rule = header
    ? { style: BorderStyle.SINGLE, size: 8, color: "000000" }
    : { style: BorderStyle.SINGLE, size: 4, color: "8C8C8C" };
  return new TableCell({
    width: { size: COLUMNS[column] ?? NUMBER_COLUMN, type: WidthType.DXA },
    borders: { bottom: rule },
    children: [
      new Paragraph({
        alignment: column === 0 ? AlignmentType.LEFT : AlignmentType.RIGHT,
        children: [new TextRun({ text: value, bold: header })],
      }),
    ],
  });
}

/** The lines table: a header row and one row repeated by `{#lineas}…{/lineas}`. */
function linesTable(): Table {
  const none = { style: BorderStyle.NONE, size: 0, color: "FFFFFF" };
  const row = (values: string[], header: boolean) =>
    new TableRow({
      ...(header ? { tableHeader: true } : {}),
      cantSplit: true,
      children: values.map((value, i) => cell(value, i, header)),
    });
  return new Table({
    width: { size: CONTENT_WIDTH, type: WidthType.DXA },
    columnWidths: COLUMNS,
    layout: TableLayoutType.FIXED,
    margins: { top: 80, bottom: 80, left: 100, right: 100 },
    borders: { top: none, left: none, right: none, insideVertical: none, bottom: none, insideHorizontal: none },
    rows: [
      row(["Descripción", "Cantidad", "Precio unitario (sin IVA)", "Importe"], true),
      row(["{#lineas}{descripcion}", "{cantidad} {unidad}", "{precio}", "{importe}{/lineas}"], false),
    ],
  });
}

function totalLine(label: string, value: string, strong = false): Paragraph {
  return new Paragraph({
    indent: { left: Math.round(CONTENT_WIDTH / 2) },
    tabStops: [{ type: TabStopType.RIGHT, position: CONTENT_WIDTH }],
    keepNext: !strong,
    children: [new TextRun({ text: label, bold: strong }), new TextRun({ children: [new Tab(), value], bold: strong })],
  });
}

/** Builds the example template as .docx bytes (turn it into .dotx with `toDotx`). */
export async function buildExampleTemplate(): Promise<Uint8Array> {
  const body: (Paragraph | Table)[] = [
    heading("{tipo}", 1),
    labelled("Número:", "{numero}"),
    labelled("Fecha:", "{fecha}"),
    labelled("Fecha de la operación:", "{fecha_operacion}"),
    // A section alone in its paragraph disappears when there is no value.
    text("{#vencimiento}"),
    labelled("Vencimiento:", "{vencimiento}"),
    text("{/vencimiento}"),
    new Paragraph({ children: [] }),
    text("{emisor_nombre}", true),
    text("NIF: {emisor_nif}"),
    text("{emisor_direccion}"),
    text("{emisor_poblacion}"),
    text("{emisor_telefono}"),
    text("{emisor_email}"),
    heading("Cliente", 2),
    text("{cliente_nombre}", true),
    text("NIF: {cliente_nif}"),
    text("{cliente_direccion}"),
    text("{cliente_poblacion} {cliente_pais}"),
    heading("Detalle", 2),
    linesTable(),
    new Paragraph({ children: [] }),
    totalLine("Base imponible", "{base}"),
    totalLine("IVA ({iva_porcentaje})", "{iva}"),
    text("{#con_irpf}"),
    totalLine("Retención IRPF ({irpf_porcentaje})", "{irpf}"),
    text("{/con_irpf}"),
    totalLine("Total", "{total}", true),
    new Paragraph({ children: [] }),
    // {texto_legal} already ends with the reason of a rectificativa, so the
    // example leaves out {motivo_rectificacion} (for templates without it).
    text("{texto_legal}"),
    text("{#iban}"),
    heading("Forma de pago", 2),
    text("Transferencia bancaria a la cuenta (IBAN) {iban}"),
    text("{/iban}"),
    text("{#notas}"),
    heading("Notas", 2),
    text("{notas}"),
    text("{/notas}"),
  ];

  const small = { size: 16, color: "505050" };
  const footer = new Footer({
    children: [
      new Paragraph({
        tabStops: [{ type: TabStopType.RIGHT, position: CONTENT_WIDTH }],
        children: [
          new TextRun({ ...small, text: "{pie}" }),
          new TextRun({
            ...small,
            children: [new Tab(), "Página ", PageNumber.CURRENT, " de ", PageNumber.TOTAL_PAGES],
          }),
        ],
      }),
    ],
  });

  const file = new DocxDocument({
    title: "{tipo} {numero}",
    creator: "opendocx",
    theme: { fonts: { headings: FONT, body: FONT } },
    styles: {
      default: {
        document: {
          run: { font: FONT, size: 20, language: { value: LANGUAGE } },
          paragraph: { spacing: { after: 60 } },
        },
        heading1: {
          run: { font: FONT, size: 36, bold: true, color: "000000" },
          paragraph: { spacing: { before: 0, after: 160 }, keepNext: true, outlineLevel: 0 },
        },
        heading2: {
          run: { font: FONT, size: 24, bold: true, color: "000000" },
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
