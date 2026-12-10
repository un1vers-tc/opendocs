import { describe, expect, it } from "vitest";
import fixture from "../../tests/fixtures/money.json";
import {
  MAX_AMOUNT,
  MoneyError,
  formatCents,
  formatEuros,
  lineAmount,
  percentage,
  totals,
} from "./money";

describe("money (shared fixture with crates/core)", () => {
  it.each(fixture.lines)("line: $name", (c) => {
    expect(lineAmount(c.quantity_milli, c.unit_price_cents)).toBe(c.amount_cents);
  });

  it.each(fixture.totals)("totals: $name", (c) => {
    expect(totals(c.lines, c.iva_bp, c.irpf_bp)).toEqual({
      base_cents: c.base_cents,
      iva_cents: c.iva_cents,
      irpf_cents: c.irpf_cents,
      total_cents: c.total_cents,
    });
  });

  it.each(fixture.format)("format: $text", (c) => {
    expect(formatCents(c.cents)).toBe(c.text);
  });

  it("adds the euro sign with a non-breaking space", () => {
    expect(formatEuros(123456)).toBe("1.234,56 €");
  });

  it("rejects out-of-range amounts, non-integers and bad rates", () => {
    expect(() => lineAmount(MAX_AMOUNT, 2000)).toThrow(MoneyError);
    expect(() => lineAmount(1.5, 100)).toThrow(MoneyError);
    expect(() => totals([MAX_AMOUNT, 1], 0, 0)).toThrow(MoneyError);
    expect(() => percentage(100, 10_001)).toThrow(MoneyError);
    expect(() => percentage(100, -1)).toThrow(MoneyError);
    expect(percentage(100, 10_000)).toBe(100);
  });
});
