import PizZip from "pizzip";
import { describe, expect, it } from "vitest";
import { buildExampleTemplate } from "./exampleTemplate";
import { OpendocxFileError, buildTemplateFile, fileKind, fromBase64, readTemplateFile, toBase64 } from "./opendocxFile";
import { prepareTemplate } from "./template";
import { liberationFor, liberationOnly, templateStyle } from "./templateLook";

const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const encode = (value: unknown) => new TextEncoder().encode(JSON.stringify(value));
const problem = (run: () => unknown) => {
  try {
    run();
  } catch (error) {
    return error instanceof OpendocxFileError ? error.code : error;
  }
  return null;
};

describe(".opendocx.json template files", () => {
  it("round-trips a template and its .docx passes the import checks again", async () => {
    const docx = await buildExampleTemplate();
    const file = buildTemplateFile({ name: "Mi plantilla", tags: ["numero"], style: { accent: "#1d4ed8" } }, docx);
    expect(fileKind(file)).toBe("template");
    const read = readTemplateFile(file);
    expect(read.name).toBe("Mi plantilla");
    expect(read.docx).toEqual(docx);
    expect(prepareTemplate(read.docx).tags).toContain("lineas.importe");
  });

  it("refuses other files, newer versions and damaged contents", () => {
    expect(problem(() => fileKind(new TextEncoder().encode("PK no es json")))).toBe("not_opendocx");
    expect(problem(() => fileKind(encode({ format: "otra-cosa", version: 1 })))).toBe("not_opendocx");
    expect(problem(() => fileKind(encode({ format: "opendocx-template", version: 2 })))).toBe("too_new");
    expect(fileKind(encode({ format: "opendocx-document", version: 1 }))).toBe("document");
    expect(problem(() => readTemplateFile(encode({ format: "opendocx-document", version: 1 })))).toBe("not_opendocx");
    const broken = { format: "opendocx-template", version: 1, template: { name: "X" }, docx: "@@@" };
    expect(problem(() => readTemplateFile(encode(broken)))).toBe("damaged");
    expect(problem(() => readTemplateFile(encode({ ...broken, template: {} })))).toBe("damaged");
    expect(fromBase64(toBase64(new Uint8Array([0, 255, 7])))).toEqual(new Uint8Array([0, 255, 7]));
  });
});

describe("template look", () => {
  function docx(styles: string, document = "<w:body/>"): Uint8Array {
    const zip = new PizZip();
    zip.file("word/styles.xml", `<w:styles xmlns:w="${W}">${styles}</w:styles>`);
    zip.file("word/document.xml", `<w:document xmlns:w="${W}">${document}</w:document>`);
    return zip.generate({ type: "uint8array" });
  }

  it("takes the heading colour and the font family", () => {
    const styles =
      `<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/><w:lang w:val="es-ES" w:eastAsia="en-US"/></w:rPr></w:rPrDefault></w:docDefaults>` +
      `<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:rPr><w:color w:val="1D4ED8"/></w:rPr></w:style>`;
    expect(templateStyle(docx(styles))).toEqual({ accent: "#1d4ed8", font: "serif" });
    expect(templateStyle(docx(""))).toEqual({ accent: null, font: "sans" });
  });

  it("names only Liberation fonts for LibreOffice, keeping symbols and languages", () => {
    expect(["Arial", "Calibri", "Times New Roman", "Courier New", "Wingdings", ""].map(liberationFor)).toEqual([
      "Liberation Sans",
      "Liberation Sans",
      "Liberation Serif",
      "Liberation Mono",
      "Wingdings",
      "",
    ]);
    const styles = `<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:lang w:val="es-ES" w:eastAsia="en-US"/></w:rPr></w:rPrDefault></w:docDefaults>`;
    const out = new PizZip(liberationOnly(docx(styles))).file("word/styles.xml")?.asText() ?? "";
    expect(out).not.toContain("Arial");
    expect(out).toContain('w:ascii="Liberation Sans"');
    expect(out).toContain('w:eastAsia="en-US"');
  });
});
