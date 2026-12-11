import { inflateRawSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import type { Document } from "../api/types";
import { buildDocx } from "./docx";

const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NBSP = " ";

/** Minimal reader for the zip produced by docx (stored or deflated entries). */
function unzip(data: Uint8Array): Map<string, string> {
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  let eocd = data.length - 22;
  while (eocd > 0 && view.getUint32(eocd, true) !== 0x06054b50) eocd--;
  const count = view.getUint16(eocd + 10, true);
  let pos = view.getUint32(eocd + 16, true);
  const decoder = new TextDecoder();
  const files = new Map<string, string>();
  for (let i = 0; i < count; i++) {
    const method = view.getUint16(pos + 10, true);
    const size = view.getUint32(pos + 20, true);
    const nameLength = view.getUint16(pos + 28, true);
    const skip = nameLength + view.getUint16(pos + 30, true) + view.getUint16(pos + 32, true);
    const local = view.getUint32(pos + 42, true);
    const name = decoder.decode(data.subarray(pos + 46, pos + 46 + nameLength));
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
    const raw = data.subarray(start, start + size);
    files.set(name, decoder.decode(method === 0 ? raw : inflateRawSync(raw)));
    pos += 46 + skip;
  }
  return files;
}

function parse(xml: string | undefined): XMLDocument {
  expect(xml).toBeTypeOf("string");
  const dom = new DOMParser().parseFromString(xml ?? "", "application/xml");
  expect(dom.getElementsByTagName("parsererror")).toHaveLength(0);
  return dom;
}

/** Text of a paragraph; `w:tab` → "\t", `w:br` → "\n". */
function paragraphText(p: Element): string {
  const part = (n: Node) =>
    n.nodeName === "w:t" ? (n.textContent ?? "") : n.nodeName === "w:tab" ? "\t" : n.nodeName === "w:br" ? "\n" : "";
  return Array.from(p.getElementsByTagNameNS(W, "r"))
    .flatMap((r) => Array.from(r.childNodes).map(part))
    .join("");
}

function paragraphs(dom: XMLDocument): string[] {
  return Array.from(dom.getElementsByTagNameNS(W, "p")).map(paragraphText);
}

function styleOf(dom: XMLDocument, text: string): string | null {
  const p = Array.from(dom.getElementsByTagNameNS(W, "p")).find((el) => paragraphText(el) === text);
  return p?.getElementsByTagNameNS(W, "pStyle")[0]?.getAttributeNS(W, "val") ?? null;
}

const invoice: Document = {
  id: "doc-1",
  kind: "factura",
  status: "emitida",
  series_code: "F",
  year: 2026,
  number: 1,
  display_number: "2026-001",
  issue_date: "2026-01-15",
  operation_date: "2026-01-10",
  due_date: "2026-02-14",
  client_id: "cli-1",
  client: {
    name: "Reformas Inventadas S.L.",
    nif: "B00000000",
    address: "Calle Falsa 123",
    postal_code: "28000",
    city: "Madrid",
    province: "Madrid",
    country: "ES",
  },
  issuer: {
    legal_name: "Ana Ejemplo Pérez",
    nif: "00000000T",
    address: "Avenida Imaginaria 7",
    postal_code: "46000",
    city: "Valencia",
    province: "Valencia",
    phone: "600 000 000",
    email: "ana@example.com",
    iban: "ES00 0000 0000 0000 0000 0000",
    logo_blob: null,
  },
  iva_mode: "general",
  iva_bp: 2100,
  irpf_bp: 1500,
  lines: [
    {
      position: 1,
      catalogue_item_id: null,
      description: "Tabique de pladur 15 mm",
      quantity_milli: 12500,
      unit: "m2",
      unit_price_cents: 1550,
      amount_cents: 19375,
    },
    {
      position: 2,
      catalogue_item_id: null,
      description: 'Remates <b> & "comillas"',
      quantity_milli: 1000,
      unit: "ud",
      unit_price_cents: 4750,
      amount_cents: 4750,
    },
  ],
  base_cents: 24125,
  iva_cents: 5066,
  irpf_cents: 3619,
  total_cents: 25572,
  legal_text: "",
  notes: "Gracias & hasta pronto",
  payment_status: "pendiente",
  paid_at: null,
  rectifies_id: null,
  rectification_reason: null,
  source_id: null,
  template_id: null,
  ready_to_issue: true,
  archived: false,
  issued_at: 1768435200,
  issued_by_device: "dev-1",
  content_hash: null,
};

describe("buildDocx", () => {
  it("writes an accessible Spanish invoice with the PDF content", async () => {
    const files = unzip(await buildDocx(invoice, { footer: "Pie <inventado>" }));
    const document = parse(files.get("word/document.xml"));
    const styles = parse(files.get("word/styles.xml"));
    const core = parse(files.get("docProps/core.xml"));
    const footer = parse(files.get("word/footer1.xml"));
    const texts = paragraphs(document);

    // Language and font on the default styles; no embedded fonts.
    const defaults = styles.getElementsByTagNameNS(W, "rPrDefault")[0];
    expect(defaults?.getElementsByTagNameNS(W, "lang")[0]?.getAttributeNS(W, "val")).toBe("es-ES");
    expect(defaults?.getElementsByTagNameNS(W, "rFonts")[0]?.getAttributeNS(W, "ascii")).toBe("Arial");
    expect([...files.keys()].some((name) => name.startsWith("word/fonts/"))).toBe(false);

    // Real headings, repeating header row, A4.
    expect(styleOf(document, "Factura")).toBe("Heading1");
    expect(styleOf(document, "Cliente")).toBe("Heading2");
    expect(styleOf(document, "Detalle")).toBe("Heading2");
    expect(styleOf(document, "Forma de pago")).toBe("Heading2");
    expect(styleOf(document, "Notas")).toBe("Heading2");
    const headerRows = document.getElementsByTagNameNS(W, "tblHeader");
    expect(headerRows).toHaveLength(1);
    expect(headerRows[0]?.parentElement?.parentElement?.textContent).toBe("DescripciónCantidadPrecio unitario (sin IVA)Importe");
    const pgSz = document.getElementsByTagNameNS(W, "pgSz")[0];
    expect([pgSz?.getAttributeNS(W, "w"), pgSz?.getAttributeNS(W, "h")]).toEqual(["11906", "16838"]);

    // Content.
    expect(texts).toContain("Número: 2026-001");
    expect(texts).toContain("Fecha: 15/01/2026");
    expect(texts).toContain("Fecha de la operación: 10/01/2026");
    expect(texts).toContain("Vencimiento: 14/02/2026");
    expect(texts).toContain(`Base imponible\t241,25${NBSP}€`);
    expect(texts).toContain(`IVA (21${NBSP}%)\t50,66${NBSP}€`);
    expect(texts).toContain(`Retención IRPF (15${NBSP}%)\t-36,19${NBSP}€`);
    expect(texts).toContain(`Total\t255,72${NBSP}€`);
    expect(texts).toContain("Transferencia bancaria a la cuenta (IBAN) ES00 0000 0000 0000 0000 0000");
    expect(texts).toContain(`12,5${NBSP}m²`);
    expect(texts.some((t) => t.startsWith("Ana Ejemplo Pérez\nNIF: 00000000T\nAvenida Imaginaria 7"))).toBe(true);
    expect(texts).toContain("Reformas Inventadas S.L.\nNIF: B00000000\nCalle Falsa 123\n28000 Madrid (Madrid)");
    expect(texts.some((t) => t.includes("BORRADOR"))).toBe(false);

    // User text is escaped and comes back intact.
    expect(texts).toContain('Remates <b> & "comillas"');
    expect(texts).toContain("Gracias & hasta pronto");
    expect(files.get("word/document.xml")).toContain("Remates &lt;b&gt; &amp;");
    expect(paragraphs(footer)[0]).toBe("Pie <inventado>\tPágina  de ");

    expect(core.getElementsByTagName("dc:title")[0]?.textContent).toBe("Factura 2026-001");
    expect(core.getElementsByTagName("dc:creator")[0]?.textContent).toBe("Ana Ejemplo Pérez");
  });

  it("puts the reference to the corrected invoice in its own paragraph", async () => {
    const corrective: Document = {
      ...invoice,
      kind: "rectificativa",
      display_number: "R-2026-001",
      iva_mode: "isp",
      iva_bp: 0,
      irpf_bp: 0,
      iva_cents: 0,
      irpf_cents: 0,
      total_cents: 24125,
      legal_text:
        "Rectifica la factura 2026-001 de 15/01/2026. Motivo: error en la cantidad.\n" +
        "Operación con inversión del sujeto pasivo.",
      notes: "",
    };
    const files = unzip(await buildDocx(corrective, { footer: "" }));
    const texts = paragraphs(parse(files.get("word/document.xml")));
    expect(texts).toContain("Rectifica la factura 2026-001 de 15/01/2026. Motivo: error en la cantidad.");
    expect(texts).toContain("Operación con inversión del sujeto pasivo.");
    expect(texts).toContain(`IVA (inversión del sujeto pasivo)\t0,00${NBSP}€`);
    expect(texts.some((t) => t.startsWith("Retención IRPF"))).toBe(false);
    expect(texts.some((t) => t.includes("IBAN"))).toBe(false);
    const core = parse(files.get("docProps/core.xml"));
    expect(core.getElementsByTagName("dc:title")[0]?.textContent).toBe("Factura rectificativa R-2026-001");
  });

  it("marks a draft invoice as having no validity", async () => {
    const draft: Document = { ...invoice, status: "borrador", display_number: null, number: null };
    const files = unzip(await buildDocx(draft, { footer: "" }));
    const texts = paragraphs(parse(files.get("word/document.xml")));
    expect(texts).toContain("BORRADOR — sin validez como factura.");
    expect(texts.some((t) => t.startsWith("Número:"))).toBe(false);
    const core = parse(files.get("docProps/core.xml"));
    expect(core.getElementsByTagName("dc:title")[0]?.textContent).toBe("Factura (borrador)");
  });

  it("adds the logo with alternative text and its real proportions", async () => {
    // A 4×2 PNG, invented for the test (same bytes as crates/export/tests/pdf.rs).
    const png = Uint8Array.from([
      0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
      0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xf0, 0xca, 0xea,
      0x34, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xc8, 0xb6, 0x5f, 0x00,
      0x47, 0x0c, 0xc8, 0x1c, 0x00, 0x84, 0x82, 0x0a, 0x51, 0x2e, 0x2a, 0xd7, 0x06, 0x00, 0x00, 0x00,
      0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]);
    const data = await buildDocx(invoice, { footer: "", logo: png });
    const files = unzip(data);
    expect([...files.keys()].some((name) => name.startsWith("word/media/"))).toBe(true);
    const xml = files.get("word/document.xml") ?? "";
    expect(xml).toMatch(/<wp:docPr[^>]*descr="Logotipo de Ana Ejemplo Pérez"/);
    // 4×2 stays 2:1 (pixels in EMU: 9525 each); never enlarged.
    expect(xml).toContain('cx="38100" cy="19050"');
  });

  it("applies the document style: accent colour, serif font and logo alignment", async () => {
    const png = Uint8Array.from([
      0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
      0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xf0, 0xca, 0xea,
      0x34, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xc8, 0xb6, 0x5f, 0x00,
      0x47, 0x0c, 0xc8, 0x1c, 0x00, 0x84, 0x82, 0x0a, 0x51, 0x2e, 0x2a, 0xd7, 0x06, 0x00, 0x00, 0x00,
      0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]);
    const style = { accent: "#1d4ed8", font: "serif", logo_position: "right" } as const;
    const files = unzip(await buildDocx(invoice, { footer: "", logo: png, style }));
    const styles = files.get("word/styles.xml") ?? "";
    const heading1 = styles.match(/<w:style[^>]*w:styleId="Heading1".*?<\/w:style>/s)?.[0] ?? "";
    expect(heading1).toContain('<w:color w:val="1D4ED8"');
    expect(heading1).toContain('w:ascii="Times New Roman"');
    expect(styles).not.toContain("Arial");
    const dom = parse(files.get("word/document.xml"));
    const logoParagraph = Array.from(dom.getElementsByTagNameNS(W, "p")).find(
      (p) => p.getElementsByTagName("wp:docPr").length > 0,
    );
    expect(logoParagraph?.getElementsByTagNameNS(W, "jc")[0]?.getAttributeNS(W, "val")).toBe("right");
    // The lines table header rule uses the accent too.
    expect(files.get("word/document.xml")).toContain('w:color="1D4ED8"');

    const plain = unzip(await buildDocx(invoice, { footer: "" }));
    expect(plain.get("word/styles.xml")).toContain("6D28D9");
    expect(plain.get("word/styles.xml")).toContain("Arial");
  });
});

