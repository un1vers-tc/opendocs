import { describe, expect, it } from "vitest";
import fixture from "../../tests/fixtures/passwords.json";
import { isWeakPassword } from "./password";

describe("isWeakPassword (shared vectors with crates/core/src/password.rs)", () => {
  for (const c of fixture.cases) {
    it(c.password, () => {
      expect(isWeakPassword(c.password, fixture.personal)).toBe(c.weak);
      if ("personalOnly" in c && c.personalOnly) expect(isWeakPassword(c.password)).toBe(false);
    });
  }
});
