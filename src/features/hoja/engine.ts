/**
 * Formula engine: HyperFormula with the Spanish function names (SUMA, PROMEDIO,
 * SI…), `;` between arguments and `,` as the decimal mark. The library is big,
 * so it is loaded on demand the first time the sheet is opened.
 */
import type { FormatId } from "./format";

export type CellResult =
  | { kind: "empty" }
  | { kind: "number"; value: number; hint: FormatId }
  | { kind: "text"; value: string }
  | { kind: "boolean"; value: boolean }
  /** `code` is what the cell shows (#¡DIV/0!), `type` the engine's error type. */
  | { kind: "error"; code: string; type: string };

export interface SheetEngine {
  /** Sets the content typed by the user ("12,5", "hola", "=SUMA(A1:A3)"); "" empties the cell. */
  set(row: number, col: number, raw: string): void;
  get(row: number, col: number): CellResult;
  destroy(): void;
}

/** Lets the user type × and ÷ (and the typographic minus) in formulas, outside of quotes. */
export function normalizeFormula(raw: string): string {
  if (!raw.startsWith("=")) return raw;
  return raw
    .split('"')
    .map((part, index) =>
      index % 2 === 0 ? part.replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-") : part,
    )
    .join('"');
}

type Grid = (string | null)[][];

export async function createEngine(
  rows: number,
  cols: number,
  cells: ReadonlyMap<string, string>,
  key: (row: number, col: number) => string,
): Promise<SheetEngine> {
  const [{ HyperFormula }, { esES }] = await Promise.all([
    import("hyperformula"),
    import("hyperformula/i18n/languages"),
  ]);
  if (!HyperFormula.getRegisteredLanguagesCodes().includes("esES")) {
    HyperFormula.registerLanguage("esES", esES);
  }

  const data: Grid = Array.from({ length: rows }, (_, r) =>
    Array.from({ length: cols }, (_, c) => {
      const raw = cells.get(key(r, c));
      return raw ? normalizeFormula(raw) : null;
    }),
  );
  const hf = HyperFormula.buildFromArray(data, {
    // GPL-3.0 edition of the library (HyperFormula 3.x), see PLAN §2.
    licenseKey: "gpl-v3",
    language: "esES",
    functionArgSeparator: ";",
    decimalSeparator: ",",
    thousandSeparator: "",
    currencySymbol: ["€"],
  });

  return {
    set(row, col, raw) {
      hf.setCellContents({ sheet: 0, row, col }, raw === "" ? null : normalizeFormula(raw));
    },
    get(row, col) {
      const address = { sheet: 0, row, col };
      const value = hf.getCellValue(address);
      if (value === null || value === undefined || value === "") return { kind: "empty" };
      if (typeof value === "number") {
        const type = hf.getCellValueDetailedType(address);
        const hint: FormatId =
          type === "NUMBER_DATE" || type === "NUMBER_DATETIME"
            ? "date"
            : type === "NUMBER_CURRENCY"
              ? "currency"
              : type === "NUMBER_PERCENT"
                ? "percent"
                : "auto";
        return { kind: "number", value, hint };
      }
      if (typeof value === "boolean") return { kind: "boolean", value };
      if (typeof value === "string") return { kind: "text", value };
      return { kind: "error", code: value.value, type: value.type };
    },
    destroy() {
      hf.destroy();
    },
  };
}
