import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { JSONContent } from "@tiptap/core";
import PizZip from "pizzip";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import sample from "../../../../tests/fixtures/editor-sample.json";
import { ApiError } from "../../../lib/api/errors";
import { es } from "../../../lib/i18n/es";
import { getToasts } from "../../../lib/ui/toast.svelte";
import { CLASS_STYLE, parseOdoc, type OdocDocument } from "../odoc";
import { buildDocx, buildDotx } from "./docx";
import { splitFields } from "./fields";
import { buildHtml } from "./html";
import { decodeText, importBytes } from "./import";
import { exportHtml, exportPdf } from "./index";

const doc = (): OdocDocument => parseOdoc(JSON.stringify(sample));

function nodes(root: JSONContent, type: string): JSONContent[] {
  const found = root.type === type ? [root] : [];
  return found.concat(...(root.content ?? []).map((c) => nodes(c, type)));
}

const text = (node: JSONContent): string =>
  node.type === "text" ? (node.text ?? "") : (node.content ?? []).map(text).join("");

function part(bytes: Uint8Array, path: string): string {
  return new PizZip(bytes).file(path)?.asText() ?? "";
}

describe("editor .docx export and import", () => {
  it("writes real headings, list numbering, a header row, alt text, page fields and es-ES", async () => {
    const bytes = await buildDocx(doc());
    const body = part(bytes, "word/document.xml");
    expect(body).toContain('w:pStyle w:val="Heading1"');
    expect(body).toContain('w:pStyle w:val="Heading2"');
    expect(body).toContain("<w:tblHeader/>");
    expect(body).toContain('descr="Esquema de la red con dos VLAN"');
    expect(body).toContain("w:numPr");
    expect(body).toContain('w:pStyle w:val="Quote"');
    expect(part(bytes, "word/styles.xml")).toContain('w:lang w:val="es-ES"');
    const footers = Object.keys(new PizZip(bytes).files).filter((f) => /^word\/footer\d*\.xml$/.test(f));
    const footer = footers.map((f) => part(bytes, f)).join("");
    expect(footer).toMatch(/<w:instrText[^>]*>\s*PAGE\s*</);
    expect(footer).toMatch(/<w:instrText[^>]*>\s*NUMPAGES\s*</);
    expect(part(bytes, "docProps/core.xml")).toContain("Trabajo de redes: VLAN");
  });

  it("round-trips through mammoth: headings, lists, table header, image alt, header and footer", async () => {
    const imported = await importBytes("trabajo.docx", await buildDocx(doc()));
    const content = imported.content;
    expect(imported.title).toBe("Trabajo de redes: VLAN");
    expect(imported.header).toBe("Alumna Inventada — ASIR 1");
    expect(imported.footer).toBe("Página {página} de {páginas}");

    const headings = nodes(content, "heading").map((h) => [h.attrs?.level, text(h)]);
    expect(headings).toEqual([
      [1, "Redes locales virtuales"],
      [2, "Ventajas"],
      [3, "Tabla de puertos"],
    ]);
    expect(nodes(content, "bulletList")).toHaveLength(1);
    expect(nodes(content, "orderedList")).toHaveLength(1);
    expect(nodes(content, "listItem").map(text)).toContain("Dominios más pequeños");
    const [table] = nodes(content, "table");
    expect(table && nodes(table, "tableHeader").map(text)).toEqual(["Puerto", "VLAN"]);
    expect(table && nodes(table, "tableCell").map(text)).toEqual(["Fa0/1", "10"]);
    const [image] = nodes(content, "image");
    expect(image?.attrs?.alt).toBe("Esquema de la red con dos VLAN");
    expect(String(image?.attrs?.src)).toMatch(/^data:image\/png;base64,/);
    expect(nodes(content, "blockquote").map(text)).toEqual(["Cita de ejemplo."]);
    expect(nodes(content, "codeBlock").map(text)).toEqual(["vlan 10\n name ALUMNOS"]);
    const marks = nodes(content, "text").flatMap((t) => (t.marks ?? []).map((m) => `${m.type}:${t.text}`));
    expect(marks).toEqual(
      expect.arrayContaining(["bold:sin cables nuevos", "italic:cursiva", "underline:subrayado", "link:enlace"]),
    );
  });

  it("reads a .docx saved by LibreOffice: page fields, no metafile, no javascript: link, no remote image", async () => {
    // tests/fixtures/editor-libreoffice.docx: invented text, saved by LibreOffice 24.2 from a flat ODT.
    const file = readFileSync(join(__dirname, "../../../../tests/fixtures/editor-libreoffice.docx"));
    const imported = await importBytes("practica.docx", new Uint8Array(file));
    expect(imported.title).toBe("Práctica inventada");
    expect(imported.footer).toBe("Página {página} de {páginas}");
    expect(nodes(imported.content, "heading").map(text)).toEqual(["Práctica inventada"]);
    const links = nodes(imported.content, "text").flatMap((t) =>
      (t.marks ?? []).filter((m) => m.type === "link").map((m) => [t.text, m.attrs?.href]),
    );
    expect(links).toEqual([["seguro", "https://example.org/apuntes"]]);
    expect(nodes(imported.content, "text").map((t) => t.text).join("")).toContain("enlace peligroso");
    // The EMF picture (Word cannot be shown here) and the linked one are not kept.
    expect(nodes(imported.content, "image")).toEqual([]);
    const json = JSON.stringify(imported.content);
    expect(json).not.toContain("javascript:");
    expect(json).not.toContain("remota.png");
  });

  it("writes landscape pages and a .dotx whose main part is a template", async () => {
    const landscape = doc();
    landscape.page.orientation = "landscape";
    const body = part(await buildDocx(landscape), "word/document.xml");
    expect(body).toMatch(/w:orient="landscape"/);
    expect(body).toMatch(/w:w="16838"/);
    const dotx = await buildDotx(doc());
    expect(part(dotx, "[Content_Types].xml")).toContain("wordprocessingml.template.main+xml");
  });
});

describe("document style in the exports", () => {
  const paper = (): OdocDocument => ({ ...doc(), style: { ...CLASS_STYLE, font: "serif", size_pt: 13 } });

  it("sets the .docx defaults: font, size, 1.5 spacing, justified text, left bold headings", async () => {
    const styles = part(await buildDocx(paper()), "word/styles.xml");
    const defaults = /<w:docDefaults>.*<\/w:docDefaults>/s.exec(styles)?.[0] ?? "";
    expect(defaults).toContain('w:ascii="Times New Roman"');
    expect(defaults).toContain('<w:sz w:val="26"/>');
    expect(defaults).toMatch(/w:line="360"/);
    expect(defaults).toContain('<w:jc w:val="both"/>');
    const heading1 = /<w:style [^>]*w:styleId="Heading1".*?<\/w:style>/s.exec(styles)?.[0] ?? "";
    expect(heading1).toContain('<w:jc w:val="left"/>');
    expect(heading1).toContain("<w:b/>");
    // The default style stays left-aligned with 1.15 spacing.
    const plain = part(await buildDocx(doc()), "word/styles.xml");
    expect(/<w:docDefaults>.*<\/w:docDefaults>/s.exec(plain)?.[0]).toContain('<w:jc w:val="left"/>');
    expect(plain).toMatch(/w:line="276"/);
  });

  it("sets the HTML body font, size and spacing and justifies paragraphs only", () => {
    const html = buildHtml(paper());
    expect(html).toContain('body { font-family: "Times New Roman", "Liberation Serif"');
    expect(html).toContain("font-size: 13pt; line-height: 1.5; }");
    expect(html).toContain("main p { text-align: justify; }");
    expect(html).toContain("h1, h2, h3 { font-weight: bold; text-align: left; }");
    expect(buildHtml(doc())).not.toContain("text-align: justify; }");
  });
});

describe("editor HTML export", () => {
  it("is a standalone Spanish page with title, header row scopes and alt text", () => {
    const html = buildHtml(doc());
    expect(html.startsWith("<!DOCTYPE html>\n<html lang=\"es\">")).toBe(true);
    expect(html).toContain("<title>Trabajo de redes: VLAN</title>");
    expect(html).toContain("default-src 'none'");
    expect(html).toContain('<h1 style="text-align: center">Redes locales virtuales</h1>');
    expect(html).toContain('<thead>\n<tr><th scope="col"><p>Puerto</p></th>');
    expect(html).toContain('alt="Esquema de la red con dos VLAN"');
    expect(html).toContain("&lt;b&gt; &amp; &quot;c&quot;");
    expect(html).toContain('<a href="https://example.org/vlan" rel="noopener noreferrer">');
    expect(html).toContain("<header>\n<p>Alumna Inventada — ASIR 1</p>\n</header>");
    // Fixed colours with a dark variant (GrayText is 3.9:1 in some browsers).
    expect(html).not.toContain("GrayText");
    expect(html).toContain("@media (prefers-color-scheme: dark)");
    // Page numbers mean nothing on a web page.
    expect(html).not.toContain("{página}");
    expect(html).not.toContain("<footer>");
  });

  it("drops unsafe links and remote images", () => {
    const unsafe = doc();
    unsafe.content = {
      type: "doc",
      content: [
        { type: "paragraph", content: [{ type: "text", text: "x", marks: [{ type: "link", attrs: { href: "javascript:alert(1)" } }] }] },
        { type: "image", attrs: { src: "https://example.org/a.png", alt: "remota" } },
      ],
    };
    const html = buildHtml(unsafe);
    expect(html).not.toContain("javascript:");
    expect(html).not.toContain("example.org");
    expect(html).toContain("<p>[remota]</p>");
  });
});

describe("editor import of Markdown and text", () => {
  it("converts Markdown and keeps nothing active or remote", async () => {
    const md = [
      "# Tema 1",
      "",
      "Texto con **negrita** y [enlace](https://example.org).",
      "",
      "- uno",
      "- dos",
      "",
      "| A | B |",
      "|---|---|",
      "| 1 | 2 |",
      "",
      "<script>alert(1)</script>",
      "",
      "![remota](https://example.org/x.png)",
    ].join("\n");
    const imported = await importBytes("apuntes.md", new TextEncoder().encode(md));
    expect(imported.title).toBe("apuntes");
    const json = JSON.stringify(imported.content);
    expect(nodes(imported.content, "heading").map(text)).toEqual(["Tema 1"]);
    expect(nodes(imported.content, "bulletList")).toHaveLength(1);
    expect(nodes(imported.content, "tableHeader").map(text)).toEqual(["A", "B"]);
    expect(json).not.toContain("example.org/x.png");
    // Raw HTML is shown as text, never run.
    expect(nodes(imported.content, "text").map((t) => t.text).join("")).toContain("<script>alert(1)</script>");
  });

  it("reads text files line by line, also in windows-1252", async () => {
    const imported = await importBytes("notas.TXT", new TextEncoder().encode("﻿uno\r\n\r\ndos\n"));
    expect(imported.content.content?.map(text)).toEqual(["uno", "", "dos"]);
    expect(decodeText(new Uint8Array([0x61, 0xf1, 0x6f]))).toBe("año");
  });

  it("refuses a .docx that would unzip to too much (zip bomb) before unzipping it", async () => {
    // A tiny zip whose directory says its one part is 200 MiB once unzipped.
    const zip = new PizZip();
    zip.file("word/document.xml", "x");
    const bytes = zip.generate({ type: "uint8array", compression: "STORE" });
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    for (let i = 0; i + 4 <= bytes.length; i++) {
      const signature = view.getUint32(i, true);
      if (signature === 0x04034b50) view.setUint32(i + 22, 200 * 1024 * 1024, true); // local header
      if (signature === 0x02014b50) view.setUint32(i + 24, 200 * 1024 * 1024, true); // directory
    }
    await expect(importBytes("bomba.docx", bytes)).rejects.toHaveProperty("code", "import_too_big");
    // Too many parts.
    const many = new PizZip();
    for (let i = 0; i <= 2000; i++) many.file(`word/media/p${i}.xml`, "");
    await expect(importBytes("partes.docx", many.generate({ type: "uint8array" }))).rejects.toHaveProperty(
      "code",
      "import_too_big",
    );
  });

  it("refuses other kinds of file and damaged Word files", async () => {
    await expect(importBytes("virus.exe", new Uint8Array([1]))).rejects.toEqual(new ApiError({ code: "import_unsupported" }));
    await expect(importBytes("viejo.docx", new Uint8Array([0xd0, 0xcf, 0x11, 0xe0]))).rejects.toHaveProperty(
      "code",
      "import_damaged",
    );
  });
});

describe("editor io helpers", () => {
  it("splits page fields with or without accent", () => {
    expect(splitFields("Página {página} de {PAGINAS}")).toEqual([
      { text: "Página " },
      { field: "page" },
      { text: " de " },
      { field: "pages" },
    ]);
    expect(splitFields("{otra}")).toEqual([{ text: "{otra}" }]);
  });
});

describe("saving exports", () => {
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("sends raw bytes, says it is working and runs one export at a time", async () => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
    const bodies: unknown[] = [];
    let finish: (path: string) => void = () => {};
    mockIPC((command, args) => {
      if (command === "editor_export_pdf") return new Promise<string>((resolve) => (finish = resolve));
      bodies.push(args);
      return "/datos/Trabajo.html";
    });
    const pdf = exportPdf(doc());
    expect(getToasts().map((t) => t.text)).toContain(es.editor.exporting.pdf);
    // A second click while the PDF is being made only says to wait.
    expect(await exportHtml(doc())).toBeNull();
    expect(getToasts().map((t) => t.text)).toContain(es.editor.exportBusy);
    finish("/datos/Trabajo.pdf");
    expect(await pdf).toBe("/datos/Trabajo.pdf");

    expect(await exportHtml(doc())).toBe("/datos/Trabajo.html");
    const body = bodies[0] as Uint8Array;
    expect(body).toBeInstanceOf(Uint8Array);
    const length = new DataView(body.buffer, body.byteOffset).getUint32(0, true);
    expect(JSON.parse(new TextDecoder().decode(body.subarray(4, 4 + length)))).toEqual({
      format: "html",
      title: "Trabajo de redes: VLAN",
    });
    expect(new TextDecoder().decode(body.subarray(4 + length, 4 + length + 15))).toBe("<!DOCTYPE html>");
  });
});
