import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import PizZip from "pizzip";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { buildExampleTemplate } from "../../lib/export/exampleTemplate";
import { invoice } from "../../lib/export/testInvoice";
import { es } from "../../lib/i18n/es";
import DocumentView from "./DocumentView.svelte";

const v = es.facturas.view;
type Calls = [string, Record<string, unknown> | undefined][];

/** `tags`: null for a template imported before its tags were kept. */
async function backend(withTemplate: boolean, tags: string[] | null = null): Promise<Calls> {
  const calls: Calls = [];
  const template = Array.from(await buildExampleTemplate());
  mockIPC((command, raw) => {
    calls.push([command, raw as Record<string, unknown>]);
    switch (command) {
      case "list_templates":
        return withTemplate
          ? [
              {
                id: "t1",
                name: "Mi plantilla",
                kind: "docx_import",
                source_blob: "h",
                tagged_blob: "h",
                is_default: true,
                tags,
                missing: [],
              },
            ]
          : [];
      case "read_blob":
        return template;
      case "get_invoice_settings":
        return { payment_terms_days: null, footer_note: "Pie inventado" };
      case "export_docx":
        return "Documentos/opendocx/Factura 2026-001.docx";
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

const props = { doc: invoice, onchange: () => {}, onopen: () => {}, onedit: () => {} };

describe("saving with the user's Word template", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("fills the template with the issued document", async () => {
    const calls = await backend(true);
    render(DocumentView, props);
    await fireEvent.click(await screen.findByRole("button", { name: v.saveWithTemplate }));
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("export_docx"));
    const args = calls.find(([c]) => c === "export_docx")?.[1] as {
      id: string;
      bytes: number[];
      withTemplate: boolean;
    };
    expect(args.id).toBe(invoice.id);
    expect(args.withTemplate).toBe(true);
    const xml = new PizZip(new Uint8Array(args.bytes)).file("word/document.xml")?.asText() ?? "";
    expect(xml).toContain("2026-001");
    expect(xml).not.toContain("{numero}");
    expect(screen.getByText(/Mi plantilla/)).toBeTruthy();
  });

  it("refuses a template that does not show mandatory data, and says which", async () => {
    const calls = await backend(true, ["tipo", "numero", "fecha", "total"]);
    render(DocumentView, props);
    expect(await screen.findByText(/no muestra .*el NIF del cliente/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: v.saveWithTemplate })).toBeNull();
    expect(calls.map(([c]) => c)).not.toContain("export_docx");
  });

  it("has no button without an imported template", async () => {
    const calls = await backend(false);
    render(DocumentView, props);
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("list_templates"));
    expect(screen.queryByRole("button", { name: v.saveWithTemplate })).toBeNull();
  });
});
