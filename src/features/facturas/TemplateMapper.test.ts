import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import PizZip from "pizzip";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { es } from "../../lib/i18n/es";
import TemplateMapper from "./TemplateMapper.svelte";

const t = es.facturas.templatesScreen;
const m = t.map;
const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const para = (text: string) => `<w:p><w:r><w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const tc = (text: string) => `<w:tc>${para(text)}</w:tc>`;

/** An invented, untagged quote as a contractor would have it in Word. */
function plainDocx(): Uint8Array {
  const zip = new PizZip();
  zip.file(
    "[Content_Types].xml",
    `<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>`,
  );
  zip.file(
    "_rels/.rels",
    `<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>`,
  );
  const table = `<w:tbl><w:tr>${tc("Concepto")}${tc("Importe")}</w:tr><w:tr>${tc("Pladur")}${tc("300,00 €")}</w:tr></w:tbl>`;
  zip.file(
    "word/document.xml",
    `<?xml version="1.0"?><w:document xmlns:w="${W}"><w:body>${para("Presupuesto nº P-77")}${table}</w:body></w:document>`,
  );
  return zip.generate({ type: "uint8array" });
}

describe("step-by-step template mapping", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("works with the keyboard alone: paragraph list, words, datum, lines row, save", async () => {
    const seen: [string, Record<string, unknown>][] = [];
    mockIPC((command, args) => {
      seen.push([command, args as Record<string, unknown>]);
      const template = { id: "t1", name: "Presupuesto", kind: "docx_import", is_default: true, tags: [], missing: [], style: {} };
      return { template, report: { missing: [], unknown: [], misplaced: [] }, already_present: false };
    });
    const onsaved = vi.fn();
    render(TemplateMapper, { onsaved, oncancel: () => {} });
    const input = screen.getByLabelText(new RegExp(m.file.replace(/[()]/g, "\\$&")));
    Object.defineProperty(input, "files", { value: [new File([plainDocx() as BlobPart], "Presupuesto.docx")] });
    await fireEvent.click(screen.getByRole("button", { name: m.open }));
    const heading = await screen.findByRole("heading", { name: m.previewTitle });
    await waitFor(() => expect(document.activeElement).toBe(heading));

    const paragraph = screen.getByLabelText(new RegExp(`^${m.paragraph}`)) as HTMLSelectElement;
    expect(paragraph.value).toBe("0");
    await fireEvent.input(screen.getByLabelText(new RegExp(`^${m.words}`)), { target: { value: "P-77" } });
    await fireEvent.change(screen.getByLabelText(new RegExp(`^${m.field}`)), { target: { value: "numero" } });
    await fireEvent.click(screen.getByRole("button", { name: m.place }));
    await waitFor(() => expect(paragraph.options[0]?.textContent).toContain("Presupuesto nº {numero}"));

    const row = screen.getByLabelText(new RegExp(`^${m.row}`)) as HTMLSelectElement;
    expect(row.selectedOptions[0]?.textContent).toContain("Pladur");
    await waitFor(() =>
      expect((screen.getByLabelText(/^Celda 2/) as HTMLSelectElement).value).toBe("importe"),
    );
    await fireEvent.click(screen.getByRole("button", { name: m.useRow }));
    await waitFor(() => expect(row.selectedOptions[0]?.textContent).toContain("{#lineas}{descripcion}"));

    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);

    await fireEvent.click(screen.getByRole("button", { name: m.save }));
    await waitFor(() => expect(onsaved).toHaveBeenCalled());
    const args = seen.find(([c]) => c === "import_template")?.[1] as { tags: string[]; name: string };
    expect(args.name).toBe("Presupuesto");
    expect(args.tags).toEqual(expect.arrayContaining(["numero", "lineas.descripcion", "lineas.importe"]));
  });
});
