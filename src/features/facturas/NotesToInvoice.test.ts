import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { es } from "../../lib/i18n/es";
import NotesToInvoice from "./NotesToInvoice.svelte";

const t = es.facturas.notes;
const note = (n: number) => ({
  id: `a${n}`,
  display_number: `A-2026-00${n}`,
  issue_date: `2026-03-0${n}`,
  total_cents: n * 10000,
});

beforeEach(() => void ((globalThis as { isTauri?: boolean }).isTauri = true));
afterEach(() => {
  cleanup();
  clearMocks();
  delete (globalThis as { isTauri?: boolean }).isTauri;
});

it("makes one invoice with the delivery notes that stay ticked", async () => {
  const sent: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "pending_notes")
      return [{ client_id: "c1", client_name: "Reformas Ejemplo SL", notes: [note(1), note(2), note(3)] }];
    sent.push([command, args]);
    return { id: "inv-1" };
  });
  const onopen = vi.fn();
  render(NotesToInvoice, { onopen });
  expect(await screen.findByRole("group", { name: "Reformas Ejemplo SL" })).toBeTruthy();
  expect(screen.getByRole("button", { name: /3 albaranes \(600,00/ })).toBeTruthy();
  await fireEvent.click(screen.getByLabelText(/A-2026-002/));
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(results.violations.map((v) => v.id)).toEqual([]);
  await fireEvent.click(screen.getByRole("button", { name: /2 albaranes \(400,00/ }));
  await waitFor(() => expect(onopen).toHaveBeenCalledWith("inv-1"));
  expect(sent).toEqual([["invoice_notes", { ids: ["a1", "a3"] }]]);
});

it("says when there is nothing to invoice", async () => {
  mockIPC(() => []);
  render(NotesToInvoice, { onopen: () => {} });
  expect(await screen.findByText(t.none)).toBeTruthy();
});
