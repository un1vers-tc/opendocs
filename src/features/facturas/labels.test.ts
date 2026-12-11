import { describe, expect, it } from "vitest";
import { documentState, isOverdue } from "./labels";

describe("isOverdue", () => {
  const invoice = {
    kind: "factura" as const,
    status: "emitida" as const,
    payment_status: "pendiente" as const,
    due_date: "2026-03-01",
  };

  it("flags an unpaid invoice after its due date", () => {
    expect(isOverdue(invoice, "2026-03-02")).toBe(true);
    expect(isOverdue(invoice, "2026-03-01")).toBe(false);
  });

  it("does not chase an invoice that was corrected or cancelled", () => {
    expect(isOverdue({ ...invoice, rectified_by: "R-2026-001" }, "2026-03-02")).toBe(false);
  });
});

describe("documentState", () => {
  it("says when a draft invoice is ready for the device with the talonario", () => {
    const draft = {
      id: "d1",
      kind: "factura" as const,
      status: "borrador" as const,
      display_number: null,
      issue_date: null,
      due_date: null,
      client_name: "Reformas Ejemplo SL",
      total_cents: 0,
      payment_status: "pendiente" as const,
      archived: false,
      ready_to_issue: true,
      rectified_by: null,
    };
    expect(documentState(draft)).toBe("Borrador · Lista para emitir");
    expect(documentState({ ...draft, kind: "presupuesto" })).toBe("Borrador");
  });
});
