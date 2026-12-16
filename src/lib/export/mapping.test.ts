import { readFileSync } from "node:fs";
import { join } from "node:path";
import PizZip from "pizzip";
import { describe, expect, it } from "vitest";
import { invoice } from "./testInvoice";
import { MappingError, PREVIEW_MARK, TemplateMap, W, guessChoice, locate, type CellChoice } from "./mapping";
import { fillTemplate, prepareTemplate } from "./template";
import { REQUIRED_LINE_TAGS, REQUIRED_TAGS, templateMissing } from "./templateNeeds";

const DOCX_MAIN = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const run = (text: string, props = "") => `<w:r>${props ? `<w:rPr>${props}</w:rPr>` : ""}<w:t xml:space="preserve">${text}</w:t></w:r>`;
const para = (...runs: string[]) => `<w:p>${runs.join("")}</w:p>`;
const tc = (text: string) => `<w:tc>${text ? para(run(text)) : "<w:p/>"}</w:tc>`;
const tr = (...cells: string[]) => `<w:tr>${cells.map(tc).join("")}</w:tr>`;

/** An invented, untagged invoice as a contractor would have it in Word. */
function plainDocx(body: string): Uint8Array {
  const zip = new PizZip();
  zip.file(
    "[Content_Types].xml",
    `<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="${DOCX_MAIN}"/></Types>`,
  );
  zip.file(
    "_rels/.rels",
    `<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>`,
  );
  zip.file(
    "word/document.xml",
    `<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="${W}"><w:body>${body}</w:body></w:document>`,
  );
  return zip.generate({ type: "uint8array" });
}

const BODY = [
  // Word split «FAC-123» in three runs; the last one is bold.
  para(run("Factura nº "), run("FAC-12"), run("3", "<w:b/>")),
  `<w:p><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:p>`,
  para(run("Total:"), "<w:r><w:tab/></w:r>", run("1.234,00 €")),
  `<w:tbl>${tr("Descripción", "Cantidad", "Precio", "Importe")}${tr("Pladur techo", "12 m²", "25,00 €", "300,00 €")}${tr("", "", "", "")}${tr("", "", "Total", "300,00 €")}</w:tbl>`,
].join("");

function texts(map: TemplateMap): string[] {
  return map.paragraphs().map((p) => p.text);
}

function runsWith(map: TemplateMap, text: string): Element[] {
  const dom = new DOMParser().parseFromString(map.xml(), "application/xml");
  return Array.from(dom.getElementsByTagNameNS(W, "t"))
    .filter((t) => (t.textContent ?? "").includes(text))
    .map((t) => t.parentNode as Element);
}

describe("assisted mapping", () => {
  it("writes a tag over text split across runs, in one run with the first character's format", () => {
    const map = new TemplateMap(plainDocx(BODY));
    expect(texts(map)[0]).toBe("Factura nº FAC-123");
    map.insertTag(0, 11, 18, "numero");
    expect(texts(map)[0]).toBe("Factura nº {numero}");
    const [tagRun, ...others] = runsWith(map, "{numero}");
    expect(others).toEqual([]);
    expect(tagRun?.getElementsByTagNameNS(W, "b")).toHaveLength(0);
    expect(tagRun?.getElementsByTagNameNS(W, "t")[0]?.textContent).toBe("{numero}");
    expect(prepareTemplate(map.bytes()).tags).toContain("numero");
  });

  it("puts a tag in an empty paragraph with its format, and keeps tabs", () => {
    const map = new TemplateMap(plainDocx(BODY));
    map.insertTag(1, 0, 0, "notas");
    expect(runsWith(map, "{notas}")[0]?.getElementsByTagNameNS(W, "i")).toHaveLength(1);
    const total = texts(map)[2] ?? "";
    expect(total).toBe("Total:\t1.234,00 €");
    map.insertTag(2, total.indexOf("1"), total.length, "total");
    expect(texts(map)[2]).toBe("Total:\t{total}");
    expect(() => map.insertTag(2, 3, 99, "total")).toThrow(MappingError);
    expect(texts(map)[2]).toBe("Total:\t{total}");
    map.undo();
    expect(texts(map)[2]).toBe("Total:\t1.234,00 €");
  });

  it("turns a table row into the lines loop", () => {
    const map = new TemplateMap(plainDocx(BODY));
    const rows = map.rows();
    expect(rows.map((r) => r.cells[0])).toEqual(["Descripción", "Pladur techo", "", ""]);
    const choices = (rows[0]?.cells ?? []).map(guessChoice);
    expect(choices).toEqual<CellChoice[]>(["descripcion", "cantidad_unidad", "precio", "importe"]);
    map.setLoopRow(1, choices, true);
    expect(map.rows().map((r) => r.cells.join(" | "))).toEqual([
      "Descripción | Cantidad | Precio | Importe",
      "{#lineas}{descripcion} | {cantidad} {unidad} | {precio} | {importe}{/lineas}",
      " |  | Total | 300,00 €",
    ]);
    expect(() => map.setLoopRow(0, choices, false)).toThrow(MappingError);
    const xml = map.xml();
    expect(new DOMParser().parseFromString(xml, "application/xml").getElementsByTagNameNS(W, "tblHeader")).toHaveLength(1);

    const { tags } = prepareTemplate(map.bytes());
    expect(tags).toEqual(expect.arrayContaining(["lineas.descripcion", "lineas.cantidad", "lineas.precio", "lineas.importe"]));
    expect(map.tags()).toEqual(expect.arrayContaining(["lineas", "lineas.unidad"]));
    const filled = new PizZip(fillTemplate(map.bytes(), invoice, { footer: "" })).file("word/document.xml")?.asText() ?? "";
    const dom = new DOMParser().parseFromString(filled, "application/xml");
    // Header, one row per invoice line, totals.
    expect(dom.getElementsByTagNameNS(W, "tr")).toHaveLength(2 + invoice.lines.length);
    expect(filled).toContain(invoice.lines[0]?.description ?? "?");
  });

  it("maps a whole invoice until nothing required is missing", () => {
    const fields = REQUIRED_TAGS.filter((tag) => tag !== "lineas");
    const body = fields.map((tag) => para(run(`Dato ${tag}`))).join("") + `<w:tbl>${tr("Concepto", "Uds.", "Precio unitario", "Importe")}${tr("a", "b", "c", "d")}</w:tbl>`;
    const map = new TemplateMap(plainDocx(body));
    expect(templateMissing(map.tags())).toEqual([...REQUIRED_TAGS, ...REQUIRED_LINE_TAGS]);
    fields.forEach((tag, index) => map.insertTag(index, 0, `Dato ${tag}`.length, tag));
    map.setLoopRow(1, (map.rows()[0]?.cells ?? []).map(guessChoice), false);
    expect(templateMissing(map.tags())).toEqual([]);
    expect(templateMissing(prepareTemplate(map.bytes()).tags)).toEqual([]);
  });

  it("marks each paragraph of the preview copy so a selection finds its paragraph", async () => {
    const map = new TemplateMap(plainDocx(BODY));
    const preview = new PizZip(map.previewBytes()).file("word/document.xml")?.asText() ?? "";
    expect(preview).toContain(`w:name="${PREVIEW_MARK}0"`);
    expect(preview).toContain(`w:name="${PREVIEW_MARK}${map.paragraphs().length - 1}"`);
    // The stored template never gets those marks.
    expect(new PizZip(map.bytes()).file("word/document.xml")?.asText()).not.toContain(PREVIEW_MARK);

    const { renderAsync } = await import("docx-preview");
    const body = document.createElement("div");
    await renderAsync(new Blob([map.previewBytes() as BlobPart]), body, undefined, { inWrapper: false, breakPages: false });
    const paragraph = body.querySelector(`#${PREVIEW_MARK}2`)?.closest("p");
    expect(paragraph?.textContent).toContain("1.234,00 €");
  });

  it("finds the selected words nearest to where they were selected", () => {
    expect(locate("1 y 1 y 1", "1", 4)).toEqual({ start: 4, end: 5 });
    expect(locate("abc", "", 9)).toEqual({ start: 3, end: 3 });
    expect(locate("abc", "x", 0)).toBeNull();
  });
});

describe("required data while mapping", () => {
  it("mirrors the core's required lists", () => {
    const source = readFileSync(join(__dirname, "../../../crates/core/src/templates.rs"), "utf8");
    const list = (name: string) =>
      [...(new RegExp(`pub const ${name}: &\\[&str\\] = &\\[([^\\]]*)\\]`).exec(source)?.[1] ?? "").matchAll(/"([a-z_]+)"/g)].map(
        (m) => m[1],
      );
    expect([...REQUIRED_TAGS]).toEqual(list("REQUIRED_TAGS"));
    expect([...REQUIRED_LINE_TAGS]).toEqual(list("REQUIRED_LINE_TAGS"));
  });
});
