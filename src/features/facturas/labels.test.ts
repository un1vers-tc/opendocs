import { describe, expect, it } from "vitest";
import { isOverdue } from "./labels";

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
