import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { es } from "./i18n/es";

const NOTICE = "opendocx genera plantillas. Consulta con tu gestor su uso para facturar.";

/** Claims the app must never make (docs/COMPLIANCE.md §2). */
const BANNED = /certificad|homologad|garantizad|verifactu/i;

function strings(value: unknown): string[] {
  if (typeof value === "string") return [value];
  if (value && typeof value === "object") return Object.values(value).flatMap(strings);
  return [];
}

describe("legal wording", () => {
  it("shows the same notice in the app, the README and the Rust core", () => {
    expect(es.ajustes.verifactuNotice).toBe(NOTICE);
    expect(readFileSync("README.md", "utf8")).toContain(NOTICE);
    expect(readFileSync("crates/core/src/lib.rs", "utf8").replace(/\s+/g, " ")).toContain(NOTICE);
  });

  it("makes no certification or guarantee claim in UI strings", () => {
    for (const text of strings(es)) expect(text).not.toMatch(BANNED);
  });

  it.each(["README.md", "docs/PRIVACIDAD.md", "docs/ACCESIBILIDAD.md", "src-tauri/tauri.conf.json"])(
    "makes no certification or guarantee claim in %s",
    (file) => {
      expect(readFileSync(file, "utf8")).not.toMatch(BANNED);
    },
  );
});
