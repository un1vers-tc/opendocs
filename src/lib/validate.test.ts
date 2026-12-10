import { describe, expect, it } from "vitest";
import fixture from "../../tests/fixtures/validate.json";
import { formatIban, validateIban, validateTaxId } from "./validate";

describe("validate (shared fixture with crates/core)", () => {
  it.each(fixture.tax_ids)("tax id: '$input'", (c) => {
    const got = validateTaxId(c.input);
    if (c.valid) {
      expect(got).toEqual({ ok: true, value: { kind: c.kind, normalized: c.normalized } });
    } else {
      expect(got).toEqual({ ok: false, error: c.error });
    }
  });

  it.each(fixture.ibans)("iban: '$input'", (c) => {
    const got = validateIban(c.input);
    if (c.valid) {
      expect(got).toEqual({ ok: true, value: c.normalized });
      expect(formatIban(c.normalized!)).toBe(c.display);
    } else {
      expect(got).toEqual({ ok: false, error: c.error });
    }
  });
});
