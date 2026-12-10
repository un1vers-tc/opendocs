import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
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
