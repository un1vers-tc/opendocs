import { readFileSync } from "node:fs";
import { join } from "node:path";
import PizZip from "pizzip";
import { describe, expect, it } from "vitest";
import type { Document } from "../api/types";
import { buildExampleTemplate } from "./exampleTemplate";
import { invoice } from "./testInvoice";
import { es } from "../i18n/es";
import {
  TemplateFileError,
  fillTemplate,
  footerOf,
  prepareTemplate,
  templateData,
  toDocx,
  toDotx,
} from "./template";

const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const DOCX_MAIN = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
/** Amounts and rates use a non-breaking space before € and %. */
const nb = (text: string) => text.replace(/ (€|%)/g, "\u00a0$1");
const DOTX_MAIN = "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";

/** A string list of crates/core/src/templates.rs, e.g. `TAGS`. */
function rustList(name: string): string[] {
  const source = readFileSync(join(__dirname, "../../../crates/core/src/templates.rs"), "utf8");
  const body = new RegExp(`pub const ${name}: &\\[&str\\] = &\\[([^\\]]*)\\]`).exec(source)?.[1] ?? "";
  return [...body.matchAll(/"([a-z_]+)"/g)].map((m) => m[1] ?? "");
}

function read(bytes: Uint8Array, name: string): string {
  return new PizZip(bytes).file(name)?.asText() ?? "";
}

function parse(xml: string): XMLDocument {
  const dom = new DOMParser().parseFromString(xml, "application/xml");
  expect(dom.getElementsByTagName("parsererror")).toHaveLength(0);
  return dom;
}

function paragraphText(p: Element): string {
  const part = (n: Node) =>
    n.nodeName === "w:t" ? (n.textContent ?? "") : n.nodeName === "w:tab" ? "\t" : n.nodeName === "w:br" ? "\n" : "";
  return Array.from(p.getElementsByTagNameNS(W, "r"))
    .flatMap((r) => Array.from(r.childNodes).map(part))
    .join("");
}

function paragraphs(xml: string): string[] {
  return Array.from(parse(xml).getElementsByTagNameNS(W, "p")).map(paragraphText);
}

const run = (text: string) => `<w:r><w:t xml:space="preserve">${text}</w:t></w:r>`;
const para = (...runs: string[]) => `<w:p>${runs.join("")}</w:p>`;
const tc = (text: string) => `<w:tc>${para(run(text))}</w:tc>`;

/** An invented tagged .docx, as a user would write it in Word (split runs included). */
function fixture(body: string, mainType = DOCX_MAIN): Uint8Array {
  const zip = new PizZip();
  zip.file(
    "[Content_Types].xml",
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="${mainType}"/></Types>`,
  );
  zip.file(
    "_rels/.rels",
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>`,
  );
  zip.file(
    "word/document.xml",
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="${W}"><w:body>${body}</w:body></w:document>`,
  );
  return zip.generate({ type: "uint8array", compression: "DEFLATE" });
}

const TAGGED = [
  // "{número}" typed in two runs with different formatting.
  para(run("Factura "), run("{núm"), `<w:r><w:rPr><w:b/></w:rPr><w:t>ero}</w:t></w:r>`),
  para(run("Cliente: {Cliente Nombre}")),
  para(run("{color_favorito}")),
  para(run("Suelto: {descripcion}")),
  `<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr>${tc("Descripción")}${tc("Importe")}</w:tr>`,
  `<w:tr>${tc("{#lineas}{descripcion}")}${tc("{importe}{/lineas}")}</w:tr></w:tbl>`,
  para(run("Total: {total}")),
  para(run("{notas}")),
].join("");


describe("imported templates", () => {
  it("finds the tags, even split across runs or written with accents", () => {
    const { tags } = prepareTemplate(fixture(TAGGED));
    expect(tags).toEqual(
      expect.arrayContaining(["numero", "cliente_nombre", "color_favorito", "descripcion", "lineas", "lineas.descripcion", "lineas.importe", "total", "notas"]),
    );
  });

  it("fills the values, escapes them and repeats the lines row", () => {
    const filled = fillTemplate(fixture(TAGGED), invoice, { footer: "" });
    const xml = read(filled, "word/document.xml");
    expect(xml).toContain("Reformas &amp; Hijos &lt;Inventados&gt;");
    expect(xml).not.toMatch(/[{}]/);
    const texts = paragraphs(xml);
    expect(texts).toContain("Factura 2026-001");
    expect(texts).toContain("Cliente: Reformas & Hijos <Inventados>");
    expect(texts).toContain("Suelto: "); // a line tag outside the loop stays empty
    expect(texts).toContain(nb("Total: 255,72 €"));
    expect(texts).toContain("Primera línea\nSegunda línea");
    expect(texts).toContain('Remates <b> & "comillas"');
    const rows = parse(xml).getElementsByTagNameNS(W, "tr");
    expect(rows).toHaveLength(3);
    expect(Array.from(rows).map((r) => paragraphText(r.getElementsByTagNameNS(W, "p")[1] as Element))).toEqual([
      "Importe",
      nb("193,75 €"),
      nb("47,50 €"),
    ]);
  });

  it("names the issuer as author and marks the text as Spanish", () => {
    const zip = new PizZip(fixture(TAGGED));
    zip.file(
      "docProps/core.xml",
      `<?xml version="1.0" encoding="UTF-8"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator>Autora de la plantilla</dc:creator><cp:lastModifiedBy>Otra persona</cp:lastModifiedBy></cp:coreProperties>`,
    );
    zip.file(
      "word/styles.xml",
      `<?xml version="1.0" encoding="UTF-8"?><w:styles xmlns:w="${W}"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>`,
    );
    const filled = fillTemplate(zip.generate({ type: "uint8array" }), invoice, { footer: "" });
    const core = read(filled, "docProps/core.xml");
    expect(core).toContain("<dc:creator>Ana Ejemplo Pérez</dc:creator>");
    expect(core).toContain("<cp:lastModifiedBy>Ana Ejemplo Pérez</cp:lastModifiedBy>");
    expect(core).toContain("<dc:title>Factura 2026-001</dc:title>");
    expect(read(filled, "word/styles.xml")).toContain('<w:sz w:val="22"/><w:lang w:val="es-ES"/></w:rPr>');
  });

  it("refuses files that are not a usable Word document", () => {
    const problem = (bytes: Uint8Array) => {
      try {
        prepareTemplate(bytes);
      } catch (error) {
        return error instanceof TemplateFileError ? [error.code, error.tags] : error;
      }
      return null;
    };
    expect(problem(new TextEncoder().encode("%PDF-1.7 inventado"))).toEqual(["not_docx", []]);
    expect(problem(fixture(para(run("{numero}")), "application/vnd.ms-word.document.macroEnabled.main+xml"))).toEqual([
      "macros",
      [],
    ]);
    // Content from the Internet or active parts: a remote template, a DDE field.
    const remote = new PizZip(fixture(para(run("{numero}"))));
    remote.file(
      "word/_rels/settings.xml.rels",
      `<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate" Target="https://ejemplo.invalid/plantilla.dotm" TargetMode="External"/></Relationships>`,
    );
    expect(problem(remote.generate({ type: "uint8array" }))).toEqual(["external", []]);
    const dde = `<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> DDEAUTO calc </w:instrText></w:r>`;
    expect(problem(fixture(para(dde)))).toEqual(["external", []]);
    // An ordinary web link is fine.
    const linked = new PizZip(fixture(para(run("{numero}"))));
    linked.file(
      "word/_rels/document.xml.rels",
      `<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://ejemplo.invalid" TargetMode="External"/></Relationships>`,
    );
    expect(problem(linked.generate({ type: "uint8array" }))).toBeNull();
    const [code, tags] = problem(fixture(para(run("Número: {numero")))) as [string, string[]];
    expect(code).toBe("syntax");
    expect(tags.join(" ")).toContain("numero");
    // Raw XML tags would break the file with a «&» in the data.
    expect(problem(fixture(para(run("{@cliente.nombre}"))))).toEqual(["syntax", ["{@cliente.nombre}"]]);
    // A "zip bomb": 120 MiB of zeros that compress to almost nothing.
    const bomb = new PizZip(fixture(para(run("{numero}"))));
    bomb.file("word/media/relleno.bin", new Uint8Array(120 * 1024 * 1024));
    expect(problem(bomb.generate({ type: "uint8array", compression: "DEFLATE" }))).toEqual(["too_big", []]);
  });

  it("turns .docx into .dotx and back by rewriting only the content type", () => {
    const docx = fixture(TAGGED);
    const dotx = toDotx(docx);
    const types = read(dotx, "[Content_Types].xml");
    expect(types).toContain(DOTX_MAIN);
    expect(types).not.toContain(DOCX_MAIN);
    expect(read(dotx, "word/document.xml")).toBe(read(docx, "word/document.xml"));
    expect(toDotx(dotx)).toBe(dotx);
    expect(read(toDocx(dotx), "[Content_Types].xml")).toBe(read(docx, "[Content_Types].xml"));
    // A .dotx picked by the user is stored as .docx.
    expect(read(prepareTemplate(dotx).bytes, "[Content_Types].xml")).toContain(DOCX_MAIN);
  });
});

describe("tag list", () => {
  it("explains every tag in Spanish in the app", () => {
    const explained = Object.keys(es.facturas.templatesScreen.tags).sort();
    expect(explained).toEqual([...rustList("TAGS"), ...rustList("LINE_TAGS")].sort());
  });

  it("fills exactly the tags the core knows", () => {
    const data = templateData(invoice, { footer: "" });
    expect(Object.keys(data).sort()).toEqual(rustList("TAGS").sort());
    const lines = data.lineas as Record<string, string>[];
    expect(Object.keys(lines[0] ?? {}).sort()).toEqual(rustList("LINE_TAGS").sort());
  });
});

describe("example template", () => {
  it("uses every tag and is filled into an accessible document", async () => {
    const example = await buildExampleTemplate();
    const { tags } = prepareTemplate(example);
    const segments = new Set(tags.flatMap((t) => t.split(".")));
    // {motivo_rectificacion} repeats the end of {texto_legal}: only for templates without it.
    for (const tag of rustList("TAGS").filter((t) => t !== "motivo_rectificacion")) expect(segments).toContain(tag);
    for (const tag of rustList("LINE_TAGS")) expect(tags).toContain(`lineas.${tag}`);
    expect(tags.filter((t) => t.split(".").some((s) => s.includes(" ")))).toEqual([]);

    const filled = fillTemplate(example, invoice, { footer: "Pie inventado" });
    const xml = read(filled, "word/document.xml");
    expect(xml).not.toMatch(/\{[a-z#/]/);
    const dom = parse(xml);
    const heading = Array.from(dom.getElementsByTagNameNS(W, "p")).find((p) => paragraphText(p) === "Factura");
    expect(heading?.getElementsByTagNameNS(W, "pStyle")[0]?.getAttributeNS(W, "val")).toBe("Heading1");
    expect(dom.getElementsByTagNameNS(W, "tblHeader")).toHaveLength(1);
    expect(dom.getElementsByTagNameNS(W, "tr")).toHaveLength(3);
    const texts = paragraphs(xml);
    expect(texts).toContain("Vencimiento: 14/02/2026");
    expect(texts).toContain("Fecha de la operación: 15/01/2026");
    expect(texts).toContain(nb("Retención IRPF (15 %)\t-36,19 €"));
    expect(texts).toContain("Transferencia bancaria a la cuenta (IBAN) ES00 0000 0000 0000 0000 0000");
    expect(texts.some((t) => /^\{|\}$/.test(t))).toBe(false);
    expect(read(filled, "docProps/core.xml")).toContain("<dc:title>Factura 2026-001</dc:title>");
    expect(read(filled, "word/footer1.xml")).toContain("Pie inventado");

    const plain = fillTemplate(example, { ...invoice, irpf_bp: 0, irpf_cents: 0, due_date: null, notes: "" }, {
      footer: "",
    });
    const plainTexts = paragraphs(read(plain, "word/document.xml"));
    expect(plainTexts.some((t) => t.startsWith("Retención IRPF"))).toBe(false);
    expect(plainTexts.some((t) => t.startsWith("Vencimiento"))).toBe(false);
    expect(plainTexts).not.toContain("Notas");
  });

  it("can be saved as a Word template", async () => {
    expect(read(toDotx(await buildExampleTemplate()), "[Content_Types].xml")).toContain(DOTX_MAIN);
  });
});

describe("footer", () => {
  it("prefers the footer frozen in the issued document", () => {
    expect(footerOf({ ...invoice, footer_text: "Pie de entonces" } as Document, "Pie de hoy")).toBe("Pie de entonces");
    expect(footerOf(invoice, "Pie de hoy")).toBe("Pie de hoy");
  });
});
