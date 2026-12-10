import { fireEvent, render, screen } from "@testing-library/svelte";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import { es } from "../lib/i18n/es";
import App from "./App.svelte";

/** Runs axe on the page. jsdom cannot compute colours: contrast.test.ts covers them. */
async function violations(): Promise<string[]> {
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  return results.violations.map(
    (v) => `${v.id}: ${v.help} @ ${v.nodes.map((n) => n.html.slice(0, 80)).join(" | ")}`,
  );
}

describe("App shell", () => {
  it("has no axe violations in any of the three sections", async () => {
    render(App);
    await screen.findByRole("tab", { name: es.tabs.facturas });
    for (const label of [es.tabs.facturas, es.tabs.editor, es.tabs.ajustes]) {
      await fireEvent.click(screen.getByRole("tab", { name: label }));
      expect(screen.getByRole("tabpanel", { name: label })).toBeTruthy();
      expect(await violations()).toEqual([]);
    }
  });

  it("shows 'Nueva factura' first in the invoices section", async () => {
    render(App);
    await screen.findByRole("button", { name: new RegExp(es.facturas.newInvoice) });
    const panel = screen.getByRole("tabpanel", { name: es.tabs.facturas });
    expect(panel.querySelector("button")?.textContent).toContain(es.facturas.newInvoice);
  });
});
