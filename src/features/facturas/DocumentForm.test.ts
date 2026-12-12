import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Document, DocumentInput } from "../../lib/api/types";
import { fieldMessage } from "../../lib/api/errors";
import { es } from "../../lib/i18n/es";
import { formatEuros } from "../../lib/money";
import DocumentForm from "./DocumentForm.svelte";

const t = es.facturas.form;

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
  client_id: null,
  client: null,
  issuer: null,
  iva_mode: "general",
  iva_bp: 2100,
  irpf_bp: 1500,
  lines: [],
  base_cents: 0,
  iva_cents: 0,
  irpf_cents: 0,
  total_cents: 0,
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

/** Fake backend; returns the inputs sent to `save_document`. */
const talon = (here: boolean) => ({
  holder_device_id: here ? "d1" : "d2",
  holder_name: here ? "Este" : "PC de casa",
  is_this_device: here,
  holder_linked: true,
  holder_listens: true,
  series_suffix: "",
  epoch: 1,
  request_pending: false,
});

function backend(holds = true): DocumentInput[] {
  const saved: DocumentInput[] = [];
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>;
    switch (command) {
      case "setup_status":
        return { installed: true, has_issuer: true, holds_numbering: holds, device_id: "d1" };
      case "sync_talonario":
        return talon(false);
      case "sync_bring_talonario":
        return { result: "received", talonario: talon(true) };
      case "get_document":
        return draft;
      case "list_clients":
        return [
          {
            id: "c1",
            name: "Reformas García SL",
            nif: "B12345674",
            address: "",
            postal_code: "",
            city: "",
            province: "",
            country: "ES",
            email: "",
            phone: "",
            notes: "",
            erased_at: null,
          },
        ];
      case "list_catalogue":
        return [
          { id: "i1", description: "Tabique de pladur", unit: "m2", unit_price_cents: 1550, active: true },
        ];
      case "get_tax_settings":
        return {
          iva_general_bp: 2100,
          iva_reducido_bp: 1000,
          irpf_options_bp: [0, 100, 700, 1500],
          irpf_default_bp: 0,
          isp_legend: "Inversión del sujeto pasivo",
          reducido_note: "",
        };
      case "issue_problems":
        return saved.at(-1)?.client_id ? [] : [{ field: "client", code: "required" }];
      case "save_document": {
        const input = args.input as DocumentInput;
        saved.push(input);
        return { ...draft, client_id: input.client_id };
      }
      default:
        throw { code: "unknown" };
    }
  });
  return saved;
}

describe("document form", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("computes totals live and saves the draft by itself", async () => {
    const saved = backend();
    render(DocumentForm, { id: "doc-1", onclose: () => {}, saveDelay: 0 });
    await screen.findByRole("heading", { name: "Factura sin número" });
    expect(await screen.findByText(t.missing)).toBeTruthy();
    // Each missing item takes the user to the field that fixes it.
    await fireEvent.click(
      screen.getByRole("button", { name: fieldMessage("client", "required") }),
    );
    expect(document.activeElement).toBe(screen.getByRole("combobox", { name: t.client }));
    expect(screen.queryByRole("button", { name: t.editClient })).toBeNull();

    const line = screen.getByRole("group", { name: "Línea 1" });
    await fireEvent.change(within(line).getByLabelText(t.pick), { target: { value: "i1" } });
    expect((within(line).getByLabelText(t.description) as HTMLInputElement).value).toBe(
      "Tabique de pladur",
    );
    await fireEvent.input(within(line).getByLabelText(t.quantity), { target: { value: "12,5" } });

    const totals = screen.getByRole("region", { name: t.totals });
    expect(totals.textContent).toContain(formatEuros(19375));
    expect(totals.textContent).toContain(formatEuros(4069));
    expect(totals.textContent).toContain(formatEuros(2906));
    expect(totals.textContent).toContain(formatEuros(20538));

    await waitFor(() =>
      expect(saved.at(-1)?.lines).toEqual([
        {
          catalogue_item_id: "i1",
          description: "Tabique de pladur",
          quantity_milli: 12500,
          unit: "m2",
          unit_price_cents: 1550,
        },
      ]),
    );
    expect(saved.at(-1)).toMatchObject({ iva_mode: "general", irpf_bp: 1500, issue_date: null });

    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("without the talonario, marks the invoice ready instead of issuing it", async () => {
    const saved = backend(false);
    render(DocumentForm, { id: "doc-1", onclose: () => {}, saveDelay: 0 });
    const ready = await screen.findByRole("checkbox", { name: t.readyToIssue });
    expect(screen.queryByRole("button", { name: es.facturas.issue.factura })).toBeNull();
    expect(ready.getAttribute("aria-describedby")).toBe("ready-hint");
    await fireEvent.click(ready);
    await waitFor(() => expect(saved.at(-1)?.ready_to_issue).toBe(true));
    // «Traer el talonario» next to the hint: once here, «Emitir» comes back.
    await fireEvent.click(screen.getByRole("button", { name: es.sync.talonario.bring }));
    expect(await screen.findByRole("button", { name: es.facturas.issue.factura })).toBeTruthy();
  });

  it("does not save a wrong number and says why", async () => {
    const saved = backend();
    render(DocumentForm, { id: "doc-1", onclose: () => {}, saveDelay: 0 });
    await screen.findByRole("heading", { name: "Factura sin número" });
    const line = screen.getByRole("group", { name: "Línea 1" });
    await fireEvent.input(within(line).getByLabelText(t.description), { target: { value: "Remates" } });
    await fireEvent.input(within(line).getByLabelText(t.quantity), { target: { value: "dos" } });
    expect(within(line).getByText(/Revisa la cantidad/)).toBeTruthy();
    expect(screen.getByText(t.unsaved)).toBeTruthy();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(saved).toEqual([]);
  });

  it("picks the client and switches to reverse charge", async () => {
    const saved = backend();
    render(DocumentForm, { id: "doc-1", onclose: () => {}, saveDelay: 0 });
    await screen.findByRole("heading", { name: "Factura sin número" });
    const combo = screen.getByRole("combobox", { name: t.client });
    await fireEvent.focus(combo);
    await fireEvent.input(combo, { target: { value: "garcia" } });
    await fireEvent.keyDown(combo, { key: "ArrowDown" });
    await fireEvent.keyDown(combo, { key: "Enter" });
    await fireEvent.click(screen.getByRole("radio", { name: t.ivaIsp }));
    await waitFor(() => expect(saved.at(-1)).toMatchObject({ client_id: "c1", iva_mode: "isp" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: t.ready })).toBeTruthy());
    // The chosen client can be completed without leaving the form.
    await fireEvent.click(screen.getByRole("button", { name: t.editClient }));
    const dialog = await screen.findByRole("dialog", { name: t.editClient });
    expect((within(dialog).getByLabelText(/NIF/) as HTMLInputElement).value).toBe("B12345674");
  });

  it("adds and removes lines, keeping the focus in place", async () => {
    backend();
    render(DocumentForm, { id: "doc-1", onclose: () => {}, saveDelay: 0 });
    await screen.findByRole("heading", { name: "Factura sin número" });
    await fireEvent.click(screen.getByRole("button", { name: t.addLine }));
    const second = screen.getByRole("group", { name: "Línea 2" });
    await waitFor(() =>
      expect(document.activeElement).toBe(within(second).getByLabelText(t.description)),
    );
    await fireEvent.click(screen.getByRole("button", { name: "Quitar línea 2" }));
    expect(screen.queryByRole("group", { name: "Línea 2" })).toBeNull();
    const first = screen.getByRole("group", { name: "Línea 1" });
    await waitFor(() =>
      expect(document.activeElement).toBe(within(first).getByLabelText(t.description)),
    );
  });
});
