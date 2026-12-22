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
  const syncDir = join(coreDir, "../../sync/src");
  const backupRs = readFileSync(join(syncDir, "backup.rs"), "utf8");
  const syncSources = readdirSync(syncDir)
    .filter((name) => name.endsWith(".rs"))
    .map((name) => readFileSync(join(syncDir, name), "utf8").split("#[cfg(test)]")[0])
    .join("\n");
  const syncErrorRs = readFileSync(join(syncDir, "error.rs"), "utf8");
  const syncErrorFn = syncErrorRs.slice(syncErrorRs.indexOf("pub fn code"), syncErrorRs.indexOf("impl fmt::Display"));
  const syncRs = readFileSync(join(coreDir, "../../../src-tauri/src/sync.rs"), "utf8");
  const pairingFailures = syncRs.slice(syncRs.indexOf("PAIRING_FAILURES"));
  const syncCommands = syncRs.split("#[cfg(test)]")[0]!;
  const backupCommands = ["backup.rs", "tools.rs"]
    .map((name) => readFileSync(join(coreDir, "../../../src-tauri/src", name), "utf8").split("#[cfg(test)]")[0]!)
    .join("\n");
  const backupCodeFn = backupRs.slice(backupRs.indexOf("pub fn code"), backupRs.indexOf("impl fmt::Display"));
  // The editor's file commands, its import and «Abrir»/«Enviar» (src-tauri/src/{odoc,editor_files,saved}.rs, io/import.ts).
  const editorCommands = ["odoc.rs", "editor_files.rs", "saved.rs"]
    .map((name) => readFileSync(join(coreDir, "../../../src-tauri/src", name), "utf8").split("#[cfg(test)]")[0])
    .join("\n");
  const editorImport = readFileSync(join(coreDir, "../../../src/features/editor/io/import.ts"), "utf8");
  // The spreadsheet's .xlsx and .csv import (src/features/hoja/io).
  const sheetIo = ["xlsx.ts", "index.ts"]
    .map((name) => readFileSync(join(coreDir, "../../../src/features/hoja/io", name), "utf8"))
    .join("\n");
  // The optional AI help (src-tauri/src/ai.rs): every `ai_*` code and the plain ones.
  const aiCommands = readFileSync(join(coreDir, "../../../src-tauri/src/ai.rs"), "utf8").split(/#\[cfg\((?:all\()?test/)[0]!;
  // Codes thrown while reading `.odoc` and `.ohoja` files in the web view.
  const fileModels = ["editor/odoc.ts", "hoja/ohoja.ts"]
    .map((name) => readFileSync(join(coreDir, "../../../src/features", name), "utf8"))
    .join("\n");

  // `.opendocx.json` files and the exact PDF (src-tauri/src/portable.rs, export/src/office.rs).
  const portableCommands = readFileSync(join(coreDir, "../../../src-tauri/src/portable.rs"), "utf8").split("#[cfg(test)]")[0]!;
  const officeRs = readFileSync(join(coreDir, "../../export/src/office.rs"), "utf8");
  const officeCodeFn = officeRs.slice(officeRs.indexOf("pub fn code"), officeRs.indexOf("impl From"));

  const codes = new Set([
    ...matches(source, /Rule\("([a-z_]+)"\)/g),
    ...matches(codeFn, /=> "([a-z_]+)"/g),
    ...matches(triggers.slice(0, triggers.indexOf("];")), /"([a-z_]+)"/g),
    ...matches(backupCodeFn, /=> "([a-z_]+)"/g),
    // Sync: refusals, the error mapping, and the Tauri layer's own codes.
    ...matches(syncSources, /Refused\("([a-z_]+)"\)/g),
    ...matches(syncSources, /refuse\(&mut channel, "([a-z_]+)"\)/g),
    ...matches(syncErrorFn, /=> "([a-z_]+)"/g),
    ...matches(syncCommands, /(?:code|with_reason)\("([a-z_]+)"/g),
    ...matches(backupCommands, /code\("([a-z_]+)"/g),
    ...matches(pairingFailures.slice(0, pairingFailures.indexOf("];")), /"([a-z_]+)"/g),
    ...matches(editorCommands, /failed\("([a-z_]+)"\)/g),
    ...matches(editorImport, /fail\("([a-z_]+)"\)/g),
    ...matches(sheetIo, /fail\("([a-z_]+)"\)/g),
    ...matches(sheetIo, /ApiError\(\{ code: "([a-z_]+)"/g),
    ...matches(aiCommands, /"(ai_[a-z_]+)"/g),
    ...matches(aiCommands, /code\("([a-z_]+)"/g),
    ...matches(portableCommands, /code\("([a-z_]+)"/g),
    ...matches(officeCodeFn, /=> "([a-z_]+)"/g),
    ...matches(fileModels, /ApiError\(\{ code: "([a-z_]+)"/g),
    ...["pair_refused", "peer_error", "schema_mismatch", "different_installation"],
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

  it("explains the .opendocx.json and exact PDF errors", () => {
    expect(errorMessage({ code: "opendocx_file_damaged" })).toMatch(/no cuadran/);
    expect(errorMessage({ code: "rectified_invoice_missing" })).toMatch(/rectificativa/);
    expect(errorMessage({ code: "exact_pdf_untagged" })).toMatch(/accesible/);
    expect(errorMessage({ code: "soffice_missing" })).toMatch(/LibreOffice/);
  });

  it("explains the AI errors without technical words", () => {
    expect(errorMessage({ code: "ai_unauthorized" })).toMatch(/no acepta tu clave/);
    expect(errorMessage({ code: "ai_no_key" })).toMatch(/^Falta la clave/);
    expect(errorMessage({ code: "ai_timeout" })).toMatch(/demasiado/);
    expect(errorMessage({ code: "ai_unreachable" })).toMatch(/No se ha podido conectar/);
    for (const [code, text] of Object.entries(es.errors.codes).filter(([c]) => c.startsWith("ai_"))) {
      expect(text, code).not.toMatch(/\b(4\d\d|5\d\d|HTTP|timeout|error)\b/i);
    }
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
