import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Document } from "../../lib/api/types";
import { es } from "../../lib/i18n/es";
import DocumentView from "./DocumentView.svelte";

const t = es.facturas.view;
const PDF = "/datos/opendocx/Factura 2026-001 - Reformas Ejemplo SL.pdf"; // invented

function doc(over: Partial<Document> = {}): Document {
  const party = { nif: "B12345674", address: "Calle Falsa 1", postal_code: "28001", city: "Madrid" };
  return {
    id: "doc-1",
    kind: "factura",
    status: "emitida",
    display_number: "2026-001",
    issue_date: "2026-03-10",
    operation_date: null,
    due_date: null,
    client: { ...party, name: "Reformas Ejemplo SL" },
    issuer: { ...party, legal_name: "Pladur Inventado", nif: "12345678Z" },
    iva_mode: "general",
    iva_bp: 2100,
    irpf_bp: 0,
    lines: [
      { position: 1, catalogue_item_id: null, description: "Tabique", quantity_milli: 1000, unit: "m2", unit_price_cents: 10000, amount_cents: 10000 },
    ],
    base_cents: 10000,
    iva_cents: 2100,
    irpf_cents: 0,
    total_cents: 12100,
    legal_text: "",
    notes: "",
    payment_status: "pendiente",
    paid_at: null,
    ready_to_issue: false,
    archived: false,
    ...over,
  } as Document;
}

describe("issued document", () => {
  let calls: [string, unknown][] = [];
  const names = () => calls.map(([name]) => name);

  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
    calls = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      if (command === "list_templates") return [];
      if (command === "export_pdf") return PDF;
      if (command === "duplicate_document") return { id: "new-1" };
      return null;
    });
  });
  afterEach(() => {
    cleanup();
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  function show(document: Document, phone: boolean) {
    const onopen = vi.fn();
    render(DocumentView, { doc: document, phone, onopen, onchange: () => {}, onedit: () => {} });
    return onopen;
  }

  it("on a phone the first button sends the PDF, and the file can be sent again", async () => {
    show(doc(), true);
    // The first thing to do comes before the data, with no scrolling.
    expect(screen.getAllByRole("button")[0]?.textContent?.trim()).toBe(t.sendPdf);
    await fireEvent.click(screen.getByRole("button", { name: t.sendPdf }));
    await fireEvent.click(await screen.findByRole("button", { name: es.saved.share }));
    await waitFor(() => expect(names().filter((n) => n === "share_saved_file")).toHaveLength(2));
    expect(calls.find(([n]) => n === "share_saved_file")?.[1]).toEqual({ path: PDF, text: "" });
    expect(screen.queryByRole("button", { name: es.saved.folder })).toBeNull();
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("on a computer it saves the PDF and offers to open it", async () => {
    show(doc(), false);
    await fireEvent.click(screen.getByRole("button", { name: t.savePdf }));
    await fireEvent.click(await screen.findByRole("button", { name: es.saved.open }));
    await waitFor(() => expect(names()).toContain("open_saved_file"));
    expect(names()).not.toContain("share_saved_file");
    expect(screen.queryByRole("button", { name: es.saved.share })).toBeNull();
  });

  it("a quote already invoiced opens its invoice, and asks before making another", async () => {
    const quote = doc({ kind: "presupuesto", display_number: "P-2026-001", invoiced_in: { id: "inv-1", display_number: "2026-007" } });
    const onopen = show(quote, false);
    expect(screen.getByText(t.invoicedIn.replace("{n}", "2026-007"))).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.openInvoice }));
    expect(onopen).toHaveBeenCalledWith("inv-1");

    await fireEvent.click(screen.getByRole("button", { name: t.toInvoice }));
    const dialog = await screen.findByRole("dialog", { name: t.invoiceAgainTitle });
    expect(names()).not.toContain("duplicate_document");
    await fireEvent.click(within(dialog).getByRole("button", { name: t.invoiceAgainYes }));
    await waitFor(() => expect(onopen).toHaveBeenCalledWith("new-1"));
  });
});

describe("messages for the client", () => {
  let calls: [string, Record<string, unknown>][] = [];
  const message = { subject: "Recordatorio: factura 2026-001", body: "Hola:\n\nTe escribo…", email: "", phone: "llamar tarde" };

  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
    calls = [];
    mockIPC((command, args) => {
      const sent = args as Record<string, unknown>;
      calls.push([command, sent]);
      if (command === "list_templates") return [];
      if (command === "export_pdf") return PDF;
      if (command === "document_message") return message;
      if (command === "open_message" && sent.to === "llamar tarde") throw { code: "invalid", field: "phone", reason: "format" };
      return null;
    });
  });
  afterEach(() => {
    cleanup();
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("proposes a reminder that can be changed and opens WhatsApp even without a good number", async () => {
    render(DocumentView, { doc: doc(), phone: false, onopen: () => {}, onchange: () => {}, onedit: () => {} });
    await fireEvent.click(screen.getByRole("button", { name: t.remind }));
    const dialog = await screen.findByRole("dialog", { name: es.facturas.send.reminderTitle });
    const text = within(dialog).getByLabelText(es.facturas.send.message) as HTMLTextAreaElement;
    await waitFor(() => expect(text.value).toBe(message.body));
    await fireEvent.input(text, { target: { value: "Hola, Ana" } });
    await waitFor(() => expect(within(dialog).getByText(/El PDF ya está guardado/)).toBeTruthy());
    await fireEvent.click(within(dialog).getByRole("button", { name: es.facturas.send.whatsapp }));
    await waitFor(() => expect(calls.filter(([c]) => c === "open_message")).toHaveLength(2));
    expect(calls.at(-1)?.[1]).toEqual({ channel: "whatsapp", to: "", subject: message.subject, body: "Hola, Ana" });
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("does not claim a paid or corrected invoice, nor a quote", () => {
    for (const over of [{ payment_status: "pagada" }, { rectified_by: "R-2026-001" }, { kind: "presupuesto" }] as const) {
      render(DocumentView, { doc: doc(over), phone: false, onopen: () => {}, onchange: () => {}, onedit: () => {} });
      expect(screen.queryByRole("button", { name: t.remind })).toBeNull();
      cleanup();
    }
  });
});
