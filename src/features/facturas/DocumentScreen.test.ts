import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Document } from "../../lib/api/types";
import { es } from "../../lib/i18n/es";
import DocumentScreen from "./DocumentScreen.svelte";

const f = es.facturas;
type Calls = [string, Record<string, unknown> | undefined][];

const client = {
  name: "Reformas Ejemplo SL",
  nif: "B12345674",
  address: "Avenida Imaginaria 2",
  postal_code: "28002",
  city: "Madrid",
  province: "",
  country: "ES",
};

const draft: Document = {
  id: "doc-1",
  kind: "factura",
  status: "borrador",
  series_code: null,
  year: null,
  number: null,
  display_number: null,
  issue_date: null,
  operation_date: null,
  due_date: null,
  client_id: "c1",
  client,
  issuer: null,
  iva_mode: "general",
  iva_bp: 2100,
  irpf_bp: 0,
  lines: [
    {
      position: 1,
      catalogue_item_id: null,
      description: "Tabique de pladur",
      quantity_milli: 10_000,
      unit: "m2",
      unit_price_cents: 1550,
      amount_cents: 15500,
    },
  ],
  base_cents: 15500,
  iva_cents: 3255,
  irpf_cents: 0,
  total_cents: 18755,
  legal_text: "",
  notes: "",
  payment_status: "pendiente",
  paid_at: null,
  rectifies_id: null,
  rectification_reason: null,
  source_id: null,
  template_id: null,
  ready_to_issue: false,
  archived: false,
  issued_at: null,
  issued_by_device: null,
  content_hash: null,
};

const issued: Document = {
  ...draft,
  status: "emitida",
  series_code: "F",
  year: 2026,
  number: 1,
  display_number: "2026-001",
  issue_date: "2026-03-10",
  issuer: {
    legal_name: "Pladur Inventado",
    nif: "12345678Z",
    address: "Calle Falsa 1",
    postal_code: "28001",
    city: "Madrid",
    province: "",
    phone: "",
    email: "",
    iban: "",
    logo_blob: null,
  },
};

function backend(start: Document): Calls {
  const calls: Calls = [];
  let current = start;
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "get_document":
        return current;
      case "list_clients":
      case "list_catalogue":
        return [];
      case "get_tax_settings":
        return {
          iva_general_bp: 2100,
          iva_reducido_bp: 1000,
          irpf_options_bp: [0, 100, 700, 1500],
          irpf_default_bp: 0,
          isp_legend: "",
          reducido_note: "",
        };
      case "issue_problems":
        return [];
      case "preview_number":
        return "2026-001";
      case "save_document":
        return current;
      case "issue_document":
        current = issued;
        return current;
      case "set_payment":
        current = { ...current, payment_status: "pagada", paid_at: args.paidAt as string };
        return current;
      case "rectify_document":
        return { ...draft, id: "doc-2", kind: "rectificativa" };
      case "get_invoice_settings":
        return { payment_terms_days: null, footer_note: "" };
      case "get_style":
        return { accent: "#6d28d9", font: "sans", logo_position: "left" };
      case "export_docx":
        return "Documentos/opendocx/Factura 2026-001 - Reformas Ejemplo SL.docx";
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

describe("document screen", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("issues a draft after a confirmation and shows it read only", async () => {
    const calls = backend(draft);
    render(DocumentScreen, { id: "doc-1", onclose: () => {}, onopen: () => {} });
    await fireEvent.click(await screen.findByRole("button", { name: f.issue.factura }));
    const dialog = await screen.findByRole("dialog", { name: f.issue.confirmTitle });
    expect(dialog.textContent).toContain(f.issue.confirmFiscal);
    expect(dialog.textContent).toContain("Recibirá el número 2026-001.");
    expect(calls.map(([c]) => c)).not.toContain("issue_document");

    await fireEvent.click(screen.getByRole("button", { name: f.issue.confirm }));
    const heading = await screen.findByRole("heading", { name: "Factura 2026-001" });
    await waitFor(() => expect(document.activeElement).toBe(heading));
    expect(screen.getByText(f.view.locked)).toBeTruthy();
    expect(screen.queryByRole("button", { name: f.form.remove })).toBeNull();
    expect(screen.getByText("Pladur Inventado")).toBeTruthy();
    expect(screen.getByRole("cell", { name: /10 m²/ })).toBeTruthy();

    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("marks an issued invoice as paid and starts a corrective invoice", async () => {
    const calls = backend(issued);
    const opened: string[] = [];
    render(DocumentScreen, { id: "doc-1", onclose: () => {}, onopen: (id: string) => opened.push(id) });
    await fireEvent.click(await screen.findByRole("button", { name: f.view.markPaid }));
    const date = screen.getByLabelText(new RegExp(f.view.payDate)) as HTMLInputElement;
    expect(date.value).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    // A date before the invoice date is refused inline, nothing is sent.
    await fireEvent.input(date, { target: { value: "2000-01-01" } });
    await fireEvent.click(screen.getByRole("button", { name: f.view.payConfirm }));
    await screen.findByText(es.errors.reasons.before_issue_date.replace("{campo}", es.errors.fields.paid_at).replace(/^./, (c) => c.toUpperCase()));
    expect(calls.map(([c]) => c)).not.toContain("set_payment");
    // Nor a date after today.
    await fireEvent.input(date, { target: { value: "2099-01-01" } });
    await fireEvent.click(screen.getByRole("button", { name: f.view.payConfirm }));
    await screen.findByText(es.errors.reasons.after_today.replace("{campo}", es.errors.fields.paid_at).replace(/^./, (c) => c.toUpperCase()));
    expect(calls.map(([c]) => c)).not.toContain("set_payment");
    await fireEvent.input(date, { target: { value: "2026-03-12" } });
    await fireEvent.click(screen.getByRole("button", { name: f.view.payConfirm }));
    await screen.findByRole("button", { name: f.view.markPending });
    expect(calls.find(([c]) => c === "set_payment")?.[1]).toMatchObject({
      status: "pagada",
      paidAt: "2026-03-12",
    });

    await fireEvent.click(screen.getByRole("button", { name: f.view.rectify }));
    await fireEvent.click(screen.getByRole("button", { name: f.view.rectifyCreate }));
    const dialog = screen.getByRole("dialog", { name: f.view.rectify });
    await waitFor(() => expect(dialog.textContent).toContain(es.errors.specific["rectification_reason.required"]));
    await fireEvent.input(screen.getByLabelText(/Motivo/), { target: { value: "Precio mal puesto" } });
    await fireEvent.click(screen.getByRole("button", { name: f.view.rectifyCreate }));
    await waitFor(() => expect(opened).toEqual(["doc-2"]));
    expect(calls).toContainEqual(["rectify_document", { id: "doc-1", reason: "Precio mal puesto" }]);
  });

  it("saves the issued invoice as a Word file", async () => {
    const calls = backend(issued);
    render(DocumentScreen, { id: "doc-1", onclose: () => {}, onopen: () => {} });
    await fireEvent.click(await screen.findByRole("button", { name: f.view.saveWord }));
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("export_docx"));
    const args = calls.find(([c]) => c === "export_docx")?.[1] as { id: string; bytes: number[] };
    expect(args.id).toBe("doc-1");
    expect(args.bytes.slice(0, 4)).toEqual([0x50, 0x4b, 3, 4]);
  });
});
