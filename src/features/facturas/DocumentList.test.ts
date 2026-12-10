import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import DocumentList from "./DocumentList.svelte";
import { documentState } from "./labels";

const t = es.facturas.filters;

const overdue = {
  id: "d1",
  kind: "factura" as const,
  status: "emitida" as const,
  display_number: "2026-001",
  issue_date: "2026-01-10",
  due_date: "2026-02-10",
  client_name: "Reformas Ejemplo SL",
  total_cents: 25572,
  payment_status: "pendiente" as const,
  archived: false,
  ready_to_issue: false,
  rectified_by: null,
};

describe("documents list", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("sends the filters and warns about overdue invoices", async () => {
    const filters: unknown[] = [];
    mockIPC((command, args) => {
      if (command !== "list_documents") throw { code: "unknown" };
      filters.push((args as { filter: unknown }).filter);
      return [overdue];
    });
    render(DocumentList, { onopen: () => {} });
    expect(await screen.findByText(t.overdueOne)).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe(t.one);

    await fireEvent.change(screen.getByLabelText(t.kind), { target: { value: "factura" } });
    await fireEvent.change(screen.getByLabelText(t.payment), { target: { value: "pendiente" } });
    await fireEvent.click(screen.getByLabelText(t.archived));
    await waitFor(() =>
      expect(filters.at(-1)).toEqual({
        kind: "factura",
        status: null,
        payment: "pendiente",
        include_archived: true,
      }),
    );
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("describes states in words", () => {
    expect(documentState(overdue, "2026-03-01")).toBe("Emitida · Pendiente de cobro · Vencida");
    expect(documentState({ ...overdue, payment_status: "pagada" }, "2026-03-01")).toBe(
      "Emitida · Cobrada",
    );
    expect(documentState({ ...overdue, kind: "presupuesto" }, "2026-03-01")).toBe("Terminado");
    expect(
      documentState({ ...overdue, rectified_by: "R-2026-001", archived: true }, "2026-01-01"),
    ).toBe("Emitida · Pendiente de cobro · Corregida con R-2026-001 · Archivado");
  });
});
