import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import { formatEuros } from "../../lib/money";
import Facturas from "./Facturas.svelte";

const t = es.facturas.wizard;
type Calls = [string, Record<string, unknown> | undefined][];

/** Fake backend: not installed yet; `complete_setup` answers with `setupReply`. */
function backend(setupReply: () => unknown): Calls {
  const calls: Calls = [];
  mockIPC((command, args) => {
    calls.push([command, args as Record<string, unknown> | undefined]);
    if (command === "setup_status") {
      return { installed: false, has_issuer: false, holds_numbering: false, device_id: "d1" };
    }
    if (command === "complete_setup") return setupReply();
    if (command === "output_folder") {
      return { path: "/home/demo/Mi unidad/opendocx", chosen: false, google_drive: true };
    }
    throw { code: "unknown" };
  });
  return calls;
}

async function type(label: RegExp, value: string): Promise<void> {
  await fireEvent.input(screen.getByLabelText(label), { target: { value } });
}

async function fillValid(): Promise<void> {
  await type(/Nombre y apellidos/, "Pladur Inventado");
  await type(/^NIF/, "12345678z");
  await type(/^Dirección/, "Calle Falsa 1");
  await type(/Código postal/, "28001");
  await type(/Población/, "Madrid");
}

describe("first-run wizard", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("appears before the first invoice and has no axe violations", async () => {
    backend(() => ({}));
    render(Facturas);
    await screen.findByRole("heading", { name: t.title });
    // Where the files will go, and that Google Drive syncs it.
    expect(await screen.findByText(es.ajustes.folderDrive, { exact: false })).toBeTruthy();
    expect(screen.getByRole("button", { name: es.ajustes.changeFolder })).toBeTruthy();
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("marks every missing field and focuses the first one", async () => {
    const calls = backend(() => ({}));
    render(Facturas);
    await screen.findByRole("heading", { name: t.title });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    const name = screen.getByLabelText(/Nombre y apellidos/);
    await waitFor(() => expect(document.activeElement).toBe(name));
    expect(name.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByText("Falta el NIF.")).toBeTruthy();
    expect(screen.getByText("Falta el código postal.")).toBeTruthy();
    expect(calls.map(([c]) => c)).not.toContain("complete_setup");
  });

  it("checks the NIF letter and the IBAN before saving", async () => {
    backend(() => ({}));
    render(Facturas);
    await screen.findByRole("heading", { name: t.title });
    await fillValid();
    await type(/^NIF/, "12345678A");
    await type(/IBAN/, "ES00 0000 0000 0000 0000 0000");
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(/^NIF/)));
    expect(screen.getByLabelText(/IBAN/).getAttribute("aria-invalid")).toBe("true");
  });

  it("saves the data and the IRPF, then shows the home screen", async () => {
    const calls = backend(() => ({}));
    render(Facturas);
    await screen.findByRole("heading", { name: t.title });
    await fillValid();
    await fireEvent.click(screen.getByRole("radio", { name: "15 %" }));
    await fireEvent.click(screen.getByRole("button", { name: t.save }));

    const home = await screen.findByRole("heading", { name: es.facturas.title });
    await waitFor(() => expect(document.activeElement).toBe(home));
    const setup = calls.find(([c]) => c === "complete_setup")?.[1];
    expect(setup).toMatchObject({
      irpfDefaultBp: 1500,
      deviceName: t.deviceDefault,
      issuer: { legal_name: "Pladur Inventado", nif: "12345678z", city: "Madrid" },
    });
  });

  it("shows a refusal of the core next to its field", async () => {
    backend(() => {
      throw { code: "invalid", field: "email", reason: "format" };
    });
    render(Facturas);
    await screen.findByRole("heading", { name: t.title });
    await fillValid();
    await type(/Correo/, "nada@");
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    const email = screen.getByLabelText(/Correo/);
    await waitFor(() => expect(document.activeElement).toBe(email));
    expect(
      screen.getByText("Revisa el correo electrónico: no tiene un formato válido."),
    ).toBeTruthy();
  });
});

describe("home screen", () => {
  const summary = {
    id: "doc-1",
    kind: "factura",
    status: "emitida",
    display_number: "2026-001",
    issue_date: "2026-03-10",
    due_date: null,
    client_name: "Reformas Ejemplo SL",
    total_cents: 25572,
    payment_status: "pendiente",
    archived: false,
    ready_to_issue: false,
    rectified_by: null,
  };

  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  function installed(): Calls {
    const calls: Calls = [];
    mockIPC((command, args) => {
      calls.push([command, args as Record<string, unknown> | undefined]);
      switch (command) {
        case "setup_status":
          return { installed: true, has_issuer: true, holds_numbering: true, device_id: "d1" };
        case "list_documents":
          return [summary];
        case "create_document":
          return { id: "new-1" };
        default:
          throw { code: "unknown" };
      }
    });
    return calls;
  }

  it("puts 'Nueva factura' first and lists the latest documents in words", async () => {
    installed();
    render(Facturas);
    const heading = await screen.findByRole("heading", { name: es.facturas.title });
    const buttons = heading.closest("section")?.querySelectorAll("button");
    expect(buttons?.[0]?.textContent).toContain(es.facturas.newInvoice);
    const open = await screen.findByRole("button", { name: "Factura 2026-001" });
    const row = open.closest("tr");
    expect(row?.textContent).toContain("10/03/2026");
    expect(row?.textContent).toContain(formatEuros(25572));
    expect(row?.textContent).toContain("Emitida · Pendiente de cobro");
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("creates a draft and moves the focus to the new screen", async () => {
    const calls = installed();
    render(Facturas);
    await fireEvent.click(await screen.findByRole("button", { name: es.facturas.newInvoice }));
    await waitFor(() => expect(document.activeElement?.tagName).toBe("H2"));
    expect(calls).toContainEqual(["create_document", { kind: "factura" }]);
    await fireEvent.click(screen.getByRole("button", { name: es.facturas.back }));
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("heading", { name: es.facturas.title })),
    );
  });

  it("shows what is owed, and opens the overdue invoices", async () => {
    installed();
    mockIPC((command) => {
      if (command === "setup_status")
        return { installed: true, has_issuer: true, holds_numbering: true, device_id: "d1" };
      if (command === "list_documents") return [{ ...summary, due_date: "2026-03-20" }];
      if (command === "money_summary")
        return {
          pending_cents: 123456, pending_count: 3, overdue_cents: 25572, overdue_count: 1,
          year: 2026, quarter: 1, quarter_base_cents: 500000, quarter_iva_cents: 105000, quarter_count: 4,
        };
      if (command === "pending_notes")
        return [{ client_id: "c1", client_name: "X", notes: [{ id: "a1" }, { id: "a2" }] }];
      throw { code: "unknown" };
    });
    render(Facturas);
    const owed = await screen.findByRole("button", { name: /Te deben/ });
    expect(owed.textContent).toContain(formatEuros(123456));
    expect(owed.textContent).toContain("3 facturas sin cobrar");
    expect(await screen.findByRole("button", { name: /2 albaranes sin facturar/ })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /1 factura vencida/ }));
    await waitFor(() =>
      expect((screen.getByLabelText(es.facturas.filters.payment) as HTMLSelectElement).value).toBe(
        "vencidas",
      ),
    );
  });
});
