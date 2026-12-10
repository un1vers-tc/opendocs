import { describe, expect, it } from "vitest";
import { cellName, columnName, parseCellName } from "./address";
import { createEngine, normalizeFormula, type CellResult, type SheetEngine } from "./engine";
import { errorExplanation } from "./explain";
import { formatDate, formatNumber } from "./format";
import { key, parseSheet, serializeSheet, SheetFileError, COLS, ROWS } from "./sheetFile";
import { es } from "../../lib/i18n/es";

async function sheet(content: Record<string, string>): Promise<SheetEngine> {
  return createEngine(ROWS, COLS, new Map(Object.entries(content)), key);
}
const at = (engine: SheetEngine, name: string): CellResult => {
  const { row, col } = parseCellName(name)!;
  return engine.get(row, col);
};

describe("addresses", () => {
  it("names columns and cells like a spreadsheet", () => {
    expect(columnName(0)).toBe("A");
    expect(columnName(25)).toBe("Z");
    expect(columnName(26)).toBe("AA");
    expect(cellName(2, 1)).toBe("B3");
    expect(parseCellName("b3")).toEqual({ row: 2, col: 1 });
    expect(parseCellName("3B")).toBeNull();
    expect(parseCellName("A0")).toBeNull();
  });
});

describe("formulas in Spanish", () => {
  it("evaluates SUMA, PROMEDIO, MIN, MAX and SI with ; and decimal commas", async () => {
    const engine = await sheet({
      A1: "10,5",
      A2: "4,5",
      A3: "5",
      B1: "=SUMA(A1:A3)",
      B2: "=PROMEDIO(A1;A2;A3)",
      B3: "=MIN(A1:A3)",
      B4: "=MAX(A1:A3)",
      B5: '=SI(A1>A2;"mayor";"menor")',
      B6: "=A1+A2*2-A3/2",
      B7: "=A1×2+A3÷5",
      B8: "=1,5+1",
    });
    expect(at(engine, "B1")).toMatchObject({ kind: "number", value: 20 });
    expect(at(engine, "B2")).toMatchObject({ kind: "number", value: 20 / 3 });
    expect(at(engine, "B3")).toMatchObject({ kind: "number", value: 4.5 });
    expect(at(engine, "B4")).toMatchObject({ kind: "number", value: 10.5 });
    expect(at(engine, "B5")).toEqual({ kind: "text", value: "mayor" });
    expect(at(engine, "B6")).toMatchObject({ value: 10.5 + 9 - 2.5 });
    expect(at(engine, "B7")).toMatchObject({ value: 22 });
    expect(at(engine, "B8")).toMatchObject({ value: 2.5 });
    engine.destroy();
  });

  it("recalculates dependants and keeps × inside quotes", async () => {
    const engine = await sheet({ A1: "2", B1: "=A1*3", C1: '="a×b"' });
    expect(at(engine, "B1")).toMatchObject({ value: 6 });
    engine.set(0, 0, "5");
    expect(at(engine, "B1")).toMatchObject({ value: 15 });
    expect(at(engine, "C1")).toEqual({ kind: "text", value: "a×b" });
    engine.set(0, 0, "");
    expect(at(engine, "A1")).toEqual({ kind: "empty" });
    expect(normalizeFormula("=2×3")).toBe("=2*3");
    expect(normalizeFormula("2×3")).toBe("2×3");
    engine.destroy();
  });

  it("reports errors with the Spanish code and an explanation", async () => {
    const engine = await sheet({
      A1: "=1/0",
      A2: "=FUNCIONRARA(1)",
      A3: "=SUMA(A1:A2",
      A4: "=A1+A1",
      A5: "=A5+1",
      A6: '="a"+1',
    });
    expect(at(engine, "A1")).toMatchObject({ kind: "error", code: "#¡DIV/0!", type: "DIV_BY_ZERO" });
    expect(at(engine, "A2")).toMatchObject({ kind: "error", code: "#¿NOMBRE?", type: "NAME" });
    expect(at(engine, "A3")).toMatchObject({ kind: "error", type: "ERROR" });
    expect(at(engine, "A4")).toMatchObject({ kind: "error", code: "#¡DIV/0!" });
    expect(at(engine, "A5")).toMatchObject({ kind: "error", type: "CYCLE" });
    expect(at(engine, "A6")).toMatchObject({ kind: "error", type: "VALUE" });
    engine.destroy();
  });

  it("reads dates and percentages typed in Spanish", async () => {
    const engine = await sheet({ A1: "15/03/2026", A2: "12,5 €", A3: "15%" });
    expect(at(engine, "A1")).toMatchObject({ kind: "number", hint: "date" });
    expect(at(engine, "A2")).toMatchObject({ kind: "number", value: 12.5, hint: "currency" });
    expect(at(engine, "A3")).toMatchObject({ kind: "number", value: 0.15, hint: "percent" });
    const a1 = at(engine, "A1");
    expect(a1.kind === "number" && formatDate(a1.value)).toBe("15/03/2026");
    engine.destroy();
  });
});

describe("error explanations", () => {
  it("has plain Spanish text for the common errors", () => {
    expect(errorExplanation("DIV_BY_ZERO")).toMatch(/dividiendo entre cero/);
    expect(errorExplanation("NAME")).toMatch(/No se reconoce/);
    expect(errorExplanation("REF")).toMatch(/celda que ya no existe/);
    expect(errorExplanation("ERROR")).toMatch(/punto y coma/);
    expect(errorExplanation("WHATEVER")).toBe(es.hoja.errors.generic);
  });
});

describe("number formats", () => {
  const NBSP = " ";
  it("formats numbers, currency, percentages and dates the Spanish way", () => {
    expect(formatNumber(1234.5, "number")).toBe("1.234,50");
    expect(formatNumber(-1234567.891, "number")).toBe("-1.234.567,89");
    expect(formatNumber(1234.5, "currency")).toBe(`1.234,50${NBSP}€`);
    expect(formatNumber(0.155, "percent")).toBe(`15,50${NBSP}%`);
    expect(formatNumber(46096, "date")).toBe("15/03/2026");
    expect(formatNumber(0.1 + 0.2, "auto")).toBe("0,3");
    expect(formatNumber(1500, "auto")).toBe("1500");
    expect(formatNumber(-0.001, "number")).toBe("0,00");
  });
});

describe("the .ohoja file", () => {
  it("round-trips what was typed and the formats", () => {
    const cells = new Map([
      ["B2", "=SUMA(A1:A3)"],
      ["A1", "12,5"],
    ]);
    const formats = new Map([["A1", "currency" as const]]);
    const text = serializeSheet({ cells, formats });
    expect(text.indexOf('"A1"')).toBeLessThan(text.indexOf('"B2"'));
    const back = parseSheet(text);
    expect([...back.cells]).toEqual([
      ["A1", "12,5"],
      ["B2", "=SUMA(A1:A3)"],
    ]);
    expect(back.formats.get("A1")).toBe("currency");
  });

  it("refuses files that are not sheets", () => {
    const problem = (text: string) => {
      try {
        parseSheet(text);
      } catch (error) {
        return error instanceof SheetFileError ? error.problem : "other";
      }
      return "none";
    };
    expect(problem("no json")).toBe("invalid");
    expect(problem("[]")).toBe("invalid");
    expect(problem('{"app":"otra","kind":"hoja","version":1}')).toBe("invalid");
    expect(problem('{"app":"opendocx","kind":"hoja","version":9}')).toBe("too_new");
    expect(problem('{"app":"opendocx","kind":"hoja","version":1,"cells":{"ZZ999":"x"}}')).toBe("invalid");
    expect(problem('{"app":"opendocx","kind":"hoja","version":1,"cells":{"A1":3}}')).toBe("invalid");
    expect(problem('{"app":"opendocx","kind":"hoja","version":1,"formats":{"A1":"raro"}}')).toBe("invalid");
    expect(problem('{"app":"opendocx","kind":"hoja","version":1}')).toBe("none");
  });
});
