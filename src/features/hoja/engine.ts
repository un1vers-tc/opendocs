/**
 * Formula engine: HyperFormula (GPL-3.0 edition) with the Spanish function
 * names (SUMA, PROMEDIO, SI…), `;` between arguments and `,` as the decimal
 * mark. The library is big, so it is loaded the first time a sheet opens.
 */
import type { Cell } from "./address";
import type { FormatId } from "./format";

export type CellResult =
  | { kind: "empty" }
  /** `hint`: the format the typed value suggests ("12,50 €" → currency). */
  | { kind: "number"; value: number; hint: FormatId }
  | { kind: "text"; value: string }
  | { kind: "boolean"; value: boolean }
  /** `code` is what the cell shows (#¡DIV/0!), `type` the engine's error type (DIV_BY_ZERO). */
  | { kind: "error"; code: string; type: string };

export interface SheetEngine {
  /**
   * Sets what the user typed ("12,5", "hola", "=SUMA(A1:A3)"); "" empties
   * the cell. Returns every cell whose result changed (the cell itself and
   * the formulas that use it).
   */
  set(row: number, col: number, raw: string): Cell[];
  /** Several cells at once, recalculated once (clearing a block, the example). */
  setMany(entries: readonly { row: number; col: number; raw: string }[]): Cell[];
  get(row: number, col: number): CellResult;
  destroy(): void;
}

/** A number written the Spanish way, with an optional € or % after it. */
const SPANISH_NUMBER = /^\s*([-+−]?)\s*(\d[\d.]*(?:,\d+)?|,\d+)\s*(€|%)?\s*$/u;

/**
 * What the engine reads for what the user typed. Formulas: `×` `÷` `−`
 * become `*` `/` `-` (outside quotes). Values: "12,5 €" and "15 %" lose the
 * space the engine does not expect, and a lone dot is a decimal mark unless
 * it groups thousands ("12.5" → 12,5 but "1.500" → 1500), as in the
 * invoice forms (src/lib/numbers.ts). Anything else is left as typed.
 */
export function engineInput(raw: string): string {
  if (raw.startsWith("=")) {
    return raw
      .split('"')
      .map((part, index) =>
        index % 2 === 0 ? part.replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-") : part,
      )
      .join('"');
  }
  const decimalDot = /^\s*[-+−]?\s*\d+\.\d+\s*(€|%)?\s*$/u.test(raw) && !/^\s*[-+−]?\s*\d{1,3}(\.\d{3})+\s*(€|%)?\s*$/u.test(raw);
  const text = decimalDot ? raw.replace(".", ",") : raw;
  const match = SPANISH_NUMBER.exec(text);
  if (!match) return raw;
  const [, sign = "", digits = "", unit = ""] = match;
  return `${sign === "−" ? "-" : sign}${digits}${unit}`;
}

/** Engine type of a numeric result → the format it suggests. */
function hintOf(type: string): FormatId {
  switch (type) {
    case "NUMBER_DATE":
    case "NUMBER_DATETIME":
      return "date";
    case "NUMBER_CURRENCY":
      return "currency";
    case "NUMBER_PERCENT":
      return "percent";
    default:
      return "auto";
  }
}

/** Builds the engine for `rows` × `cols` cells; `cells` holds what was typed, by address. */
export async function createEngine(
  rows: number,
  cols: number,
  cells: ReadonlyMap<string, string>,
  key: (row: number, col: number) => string,
): Promise<SheetEngine> {
  // Only the Spanish pack, not every language of the library.
  const [{ HyperFormula }, { default: esES }] = await Promise.all([
    import("hyperformula"),
    import("hyperformula/i18n/languages/esES"),
  ]);
  if (!HyperFormula.getRegisteredLanguagesCodes().includes("esES")) {
    HyperFormula.registerLanguage("esES", esES);
  }

  const data = Array.from({ length: rows }, (_, r) =>
    Array.from({ length: cols }, (_, c) => {
      const raw = cells.get(key(r, c));
      return raw ? engineInput(raw) : null;
    }),
  );
  const hf = HyperFormula.buildFromArray(data, {
    // The GPL-3.0 edition of HyperFormula (PLAN §2).
    licenseKey: "gpl-v3",
    language: "esES",
    functionArgSeparator: ";",
    decimalSeparator: ",",
    thousandSeparator: ".",
    currencySymbol: ["€"],
    dateFormats: ["DD/MM/YYYY", "DD/MM/YY"],
    localeLang: "es-ES",
  });

  const setMany: SheetEngine["setMany"] = (entries) => {
    const changes = hf.batch(() => {
      for (const { row, col, raw } of entries) {
        hf.setCellContents({ sheet: 0, row, col }, raw === "" ? null : engineInput(raw));
      }
    });
    // The cells set (an emptied cell may not be reported) and every result that changed.
    const seen = new Set(entries.map(({ row, col }) => `${row}:${col}`));
    const changed: Cell[] = entries.map(({ row, col }) => ({ row, col }));
    for (const change of changes) {
      if (!("address" in change) || change.address.sheet !== 0) continue;
      const { row, col } = change.address;
      if (seen.has(`${row}:${col}`)) continue;
      seen.add(`${row}:${col}`);
      changed.push({ row, col });
    }
    return changed;
  };

  return {
    set: (row, col, raw) => setMany([{ row, col, raw }]),
    setMany,
    get(row, col) {
      const address = { sheet: 0, row, col };
      const value = hf.getCellValue(address);
      if (value === null || value === undefined || value === "") return { kind: "empty" };
      if (typeof value === "number") {
        return { kind: "number", value, hint: hintOf(hf.getCellValueDetailedType(address)) };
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
