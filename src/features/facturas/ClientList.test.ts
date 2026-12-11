import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Client } from "../../lib/api/types";
import { es } from "../../lib/i18n/es";
import ClientList from "./ClientList.svelte";

const t = es.facturas.clientsScreen;
type Calls = [string, Record<string, unknown> | undefined][];

function client(id: string, name: string, nif: string): Client {
  return {
    id,
    name,
    nif,
    address: "",
    postal_code: "",
    city: "Madrid",
    province: "",
    country: "ES",
    email: "",
    phone: "",
    notes: "",
    erased_at: null,
  };
}

/** Fake backend with an in-memory list of invented clients. */
function backend(): Calls {
  const calls: Calls = [];
  let clients = [
    client("c1", "Reformas García SL", "B12345674"),
    client("c2", "Ana Inventada", ""),
  ];
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "list_clients":
        return clients;
      case "save_client": {
        const input = args.input as Client;
        if (input.email === "mal") throw { code: "invalid", field: "email", reason: "format" };
        const saved = { ...input, id: (args.id as string | null) ?? "c3", erased_at: null };
        clients = [...clients.filter((c) => c.id !== saved.id), saved];
        return saved;
      }
      case "delete_client":
        clients = clients.filter((c) => c.id !== args.id);
        return null;
      case "erase_client":
        clients = clients.filter((c) => c.id !== args.id);
        return { documents_cleared: 1, invoices_kept: 2 };
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

describe("clients screen", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("lists and searches clients without accents", async () => {
    backend();
    render(ClientList);
    await screen.findByRole("button", { name: "Reformas García SL" });
    await fireEvent.input(screen.getByLabelText(t.search), { target: { value: "garcia" } });
    expect(screen.queryByRole("button", { name: "Ana Inventada" })).toBeNull();
    await fireEvent.input(screen.getByLabelText(t.search), { target: { value: "pladur" } });
    expect(screen.getByText(t.noMatch)).toBeTruthy();
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("adds a client, checking the NIF first", async () => {
    const calls = backend();
    render(ClientList);
    await screen.findByRole("button", { name: "Ana Inventada" });
    await fireEvent.click(screen.getByRole("button", { name: t.add }));
    const dialog = screen.getByRole("dialog", { name: t.add });
    expect(dialog.hasAttribute("open")).toBe(true);

    await fireEvent.input(screen.getByLabelText(/Nombre o razón social/), {
      target: { value: "Pladur Ejemplo SL" },
    });
    await fireEvent.input(screen.getByLabelText(/^NIF/), { target: { value: "A12345670" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(/^NIF/)));
    expect(calls.map(([c]) => c)).not.toContain("save_client");

    await fireEvent.input(screen.getByLabelText(/^NIF/), { target: { value: "A12345674" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await screen.findByRole("button", { name: "Pladur Ejemplo SL" });
    expect(dialog.hasAttribute("open")).toBe(false);
    expect(calls).toContainEqual([
      "save_client",
      expect.objectContaining({ id: null, input: expect.objectContaining({ nif: "A12345674" }) }),
    ]);
  });

  it("shows a refusal of the core next to its field", async () => {
    backend();
    render(ClientList);
    await fireEvent.click(await screen.findByRole("button", { name: "Ana Inventada" }));
    await fireEvent.input(screen.getByLabelText(/Correo/), { target: { value: "mal" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await screen.findByText("Revisa el correo electrónico: no tiene un formato válido.");
    expect(screen.getByLabelText(/Correo/).getAttribute("aria-invalid")).toBe("true");
  });

  it("asks before deleting a client", async () => {
    const calls = backend();
    render(ClientList);
    await fireEvent.click(await screen.findByRole("button", { name: "Ana Inventada" }));
    await fireEvent.click(screen.getByRole("button", { name: t.remove }));
    expect(screen.getByRole("alert").textContent).toBe(t.confirmRemove);
    expect(calls.map(([c]) => c)).not.toContain("delete_client");
    await fireEvent.click(screen.getByRole("button", { name: t.confirmYes }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Ana Inventada" })).toBeNull());
    expect(calls).toContainEqual(["delete_client", { id: "c2" }]);
  });

  it("erases the personal data only after the retention warning", async () => {
    const calls = backend();
    render(ClientList);
    await fireEvent.click(await screen.findByRole("button", { name: "Ana Inventada" }));
    await fireEvent.click(screen.getByRole("button", { name: t.erase }));
    const warning = screen.getByRole("alert").textContent ?? "";
    expect(warning).toContain("4 años");
    expect(warning).toContain("6 años");
    expect(warning).toContain("gestor");
    expect(warning).toContain("copias de seguridad");
    expect(calls.map(([c]) => c)).not.toContain("erase_client");
    // Focus goes to the safe choice, and back to the button when declining.
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: t.confirmNo })),
    );
    await fireEvent.click(screen.getByRole("button", { name: t.confirmNo }));
    expect(calls.map(([c]) => c)).not.toContain("erase_client");
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: t.erase })),
    );
    await fireEvent.click(screen.getByRole("button", { name: t.erase }));
    await fireEvent.click(screen.getByRole("button", { name: t.eraseYes }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Ana Inventada" })).toBeNull());
    expect(calls).toContainEqual(["erase_client", { id: "c2" }]);
  });
});
