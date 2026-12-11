import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { es } from "../i18n/es";
import { ApiError, errorMessage, fieldMessage } from "./errors";
import { issueDocument } from "./facturas";

const coreDir = join(__dirname, "../../../crates/core/src");

/** Rust sources of the core crate without their test modules. */
function coreSources(): string {
  return readdirSync(coreDir)
    .filter((name) => name.endsWith(".rs"))
    .map((name) => readFileSync(join(coreDir, name), "utf8").split("#[cfg(test)]")[0])
    .join("\n");
}

function matches(text: string, pattern: RegExp): Set<string> {
  return new Set([...text.matchAll(pattern)].map((m) => m[1] ?? ""));
}

describe("every error of the core has a Spanish message", () => {
  const source = coreSources();
  const errorRs = readFileSync(join(coreDir, "error.rs"), "utf8");
  const codeFn = errorRs.slice(errorRs.indexOf("pub fn code"), errorRs.indexOf("impl fmt::Display"));
  const triggers = errorRs.slice(errorRs.indexOf("TRIGGER_RULES"));
  const backupRs = readFileSync(join(coreDir, "../../sync/src/backup.rs"), "utf8");
  const backupCodeFn = backupRs.slice(backupRs.indexOf("pub fn code"), backupRs.indexOf("impl fmt::Display"));

  const codes = new Set([
    ...matches(source, /Rule\("([a-z_]+)"\)/g),
    ...matches(codeFn, /=> "([a-z_]+)"/g),
    ...matches(triggers.slice(0, triggers.indexOf("];")), /"([a-z_]+)"/g),
    ...matches(backupCodeFn, /=> "([a-z_]+)"/g),
  ]);
  const reasons = new Set([
    ...matches(source, /code: "([a-z_]+)"/g),
    ...matches(source, /add\("[a-z_]+", "([a-z_]+)"\)/g),
    ...matches(source, /ValidationError::\w+ => "([a-z_]+)"/g),
  ]);
  const fields = new Set([
    ...matches(source, /field: "([a-z_]+)"/g),
    ...matches(source, /add\("([a-z_]+)"/g),
    ...matches(source, /(?:required|validate|clean)\("([a-z_]+)"/g),
  ]);

  it("finds the codes in the Rust sources", () => {
    expect(codes.size).toBeGreaterThan(15);
    expect(reasons.size).toBeGreaterThan(10);
    expect(fields.size).toBeGreaterThan(15);
  });

  it.each([...codes])("code %s", (code) => {
    expect(Object.keys(es.errors.codes)).toContain(code);
  });
  it.each([...reasons])("reason %s", (reason) => {
    expect(Object.keys(es.errors.reasons)).toContain(reason);
  });
  it.each([...fields])("field %s", (field) => {
    expect(Object.keys(es.errors.fields)).toContain(field);
  });
});

describe("messages", () => {
  it("names the field in plain words", () => {
    expect(fieldMessage("postal_code", "required")).toBe("Falta el código postal.");
    expect(fieldMessage("issue_date", "future_date")).toBe("La fecha no puede ser posterior a hoy.");
    expect(fieldMessage("client_nif", "required")).toMatch(/^Falta el NIF del cliente\./);
    expect(fieldMessage("unknown_field", "unknown_reason")).toBe("Revisa este dato.");
  });

  it("turns any error into a message", () => {
    expect(errorMessage(new ApiError({ code: "invalid", field: "nif", reason: "check" }))).toBe(
      "Revisa el NIF: parece que hay un error al escribirlo.",
    );
    expect(errorMessage({ code: "issued_document_immutable" })).toMatch(/rectificativa/);
    expect(errorMessage(new TypeError("boom"))).toBe(es.errors.codes.unknown);
    expect(errorMessage("texto")).toBe(es.errors.codes.unknown);
  });
});

describe("command calls", () => {
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("refuses outside the installed app", async () => {
    await expect(issueDocument("x")).rejects.toMatchObject({ code: "not_available" });
  });

  it("passes arguments and returns typed errors", async () => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
    const seen: unknown[] = [];
    mockIPC((command, args) => {
      seen.push([command, args]);
      throw { code: "lease_not_held", holder: "movil" };
    });
    const failure = issueDocument("doc-1");
    await expect(failure).rejects.toBeInstanceOf(ApiError);
    await expect(failure).rejects.toMatchObject({ code: "lease_not_held", holder: "movil" });
    expect(seen).toEqual([["issue_document", { id: "doc-1" }]]);
  });
});
