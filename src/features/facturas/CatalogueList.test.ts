import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { CatalogueItem } from "../../lib/api/types";
import { es } from "../../lib/i18n/es";
import { formatEuros } from "../../lib/money";
import CatalogueList from "./CatalogueList.svelte";

const t = es.facturas.catalogueScreen;
type Calls = [string, Record<string, unknown> | undefined][];

function backend(): Calls {
  const calls: Calls = [];
  let items: CatalogueItem[] = [
    { id: "i1", description: "Tabique de pladur", unit: "m2", unit_price_cents: 1550, active: true },
  ];
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "list_catalogue":
        return items;
      case "save_catalogue_item": {
        const saved = { ...(args.input as CatalogueItem), id: (args.id as string) ?? "i2" };
        items = [...items.filter((i) => i.id !== saved.id), saved];
        return saved;
      }
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

describe("catalogue screen", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("shows jobs with unit and price and has no axe violations", async () => {
    backend();
    render(CatalogueList);
    const job = await screen.findByRole("button", { name: "Tabique de pladur" });
    expect(job.closest("tr")?.textContent).toContain(formatEuros(1550));
    expect(job.closest("tr")?.textContent).toContain("m²");
    await fireEvent.click(job);
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("saves a new job with the price in cents", async () => {
    const calls = backend();
    render(CatalogueList);
    await screen.findByRole("button", { name: "Tabique de pladur" });
    await fireEvent.click(screen.getByRole("button", { name: t.add }));
    await fireEvent.input(screen.getByLabelText(/Descripción/), { target: { value: "Remates" } });
    await fireEvent.change(screen.getByLabelText(t.unit), { target: { value: "ml" } });
    await fireEvent.input(screen.getByLabelText(/Precio/), { target: { value: "47,5x" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(/Precio/)));
    expect(screen.getByText(/escribe solo números/)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(/Precio/), { target: { value: "47,50" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await screen.findByRole("button", { name: "Remates" });
    expect(calls).toContainEqual([
      "save_catalogue_item",
      {
        id: null,
        input: { description: "Remates", unit: "ml", unit_price_cents: 4750, active: true },
      },
    ]);
  });
});
