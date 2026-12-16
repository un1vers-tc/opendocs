import { describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import { cellName, columnName, parseCellName, parseRect, rectName, rectOf } from "./address";
import { createEngine, engineInput, type CellResult, type SheetEngine } from "./engine";
import { errorExplanation } from "./explain";
import { formatNumber } from "./format";
import { moveTo } from "./nav";
import { MAX_COLS, MAX_ROWS, newSheet, parseSheet, serializeSheet } from "./ohoja";
import { cellView } from "./view";

const NBSP = " ";

async function sheet(content: Record<string, string>): Promise<SheetEngine> {
  return createEngine(20, 6, new Map(Object.entries(content)), cellName);
}
const at = (engine: SheetEngine, name: string): CellResult => {
  const { row, col } = parseCellName(name)!;
  return engine.get(row, col);
};
/** What the cell shows, with its format. */
const shown = (engine: SheetEngine, name: string, format: Parameters<typeof cellView>[1] = "auto") =>
  cellView(at(engine, name), format).text;

describe("formulas in Spanish (task 5.2)", () => {
  it("computes SUMA, PROMEDIO and + − × ÷ with ; and decimal commas", async () => {
    const engine = await sheet({
      A1: "10,5",
      A2: "4,5",
      A3: "5",
      B1: "=SUMA(A1:A3)",
      B2: "=PROMEDIO(A1;A2;A3)",
      B3: "=A1+A2*2-A3/2",
      B4: "=A1×2+A3÷5−1",
      B5: "=(A1+A2)*1,21",
      B6: '=SI(A1>A2;"mayor";"menor")',
      B7: "=SUM(A1:A3)",
    });
    expect(at(engine, "B1")).toMatchObject({ kind: "number", value: 20 });
    expect(shown(engine, "B2")).toBe("6,6666666667");
    expect(at(engine, "B3")).toMatchObject({ value: 17 });
    expect(at(engine, "B4")).toMatchObject({ value: 21 });
    expect(shown(engine, "B5", "currency")).toBe(`18,15${NBSP}€`);
    expect(at(engine, "B6")).toEqual({ kind: "text", value: "mayor" });
    // English names work too, for students used to them.
    expect(at(engine, "B7")).toMatchObject({ value: 20 });
    engine.destroy();
  });

  it("recalculates the formulas that use a changed cell and reports them", async () => {
    const engine = await sheet({ A1: "2", B1: "=A1*3", C1: "=B1+1", D1: '="a×b"' });
    const changed = engine.set(0, 0, "5");
    expect(changed.map((c) => cellName(c.row, c.col)).sort()).toEqual(["A1", "B1", "C1"]);
    expect(at(engine, "C1")).toMatchObject({ value: 16 });
    // × inside quotes is text, not a multiplication.
    expect(at(engine, "D1")).toEqual({ kind: "text", value: "a×b" });
    engine.setMany([
      { row: 0, col: 0, raw: "" },
      { row: 0, col: 1, raw: "" },
    ]);
    expect(at(engine, "A1")).toEqual({ kind: "empty" });
    expect(at(engine, "C1")).toMatchObject({ value: 1 });
    engine.destroy();
  });

  it("explains every error in plain Spanish", async () => {
    const engine = await sheet({
      A1: "=1/0",
      A2: "=FUNCIONRARA(1)",
      A3: "=SUMA(A1:A2",
      A4: "=A4+1",
      A5: '="a"+1',
      A6: "=RAIZ(-1)",
      A7: "=PROMEDIO(F1:F3)",
    });
    const error = (name: string) => {
      const result = at(engine, name);
      return result.kind === "error" ? [result.code, result.type] : [result.kind];
    };
    expect(error("A1")).toEqual(["#¡DIV/0!", "DIV_BY_ZERO"]);
    expect(error("A2")).toEqual(["#¿NOMBRE?", "NAME"]);
    expect(error("A3")).toEqual(["#ERROR!", "ERROR"]);
    expect(error("A4")).toEqual(["#CYCLE!", "CYCLE"]);
    expect(error("A5")).toEqual(["#¡VALOR!", "VALUE"]);
    expect(error("A6")).toEqual(["#¡NUM!", "NUM"]);
    expect(error("A7")).toEqual(["#¡DIV/0!", "DIV_BY_ZERO"]);
    for (const type of ["DIV_BY_ZERO", "NAME", "ERROR", "CYCLE", "VALUE", "NUM", "REF", "NA", "SPILL"]) {
      expect(errorExplanation(type)).toBe(es.hoja.errors[type as keyof typeof es.hoja.errors]);
    }
    expect(errorExplanation("ERROR")).toMatch(/punto y coma/);
    expect(errorExplanation("OTRO")).toBe(es.hoja.errors.generic);
    expect(cellView(at(engine, "A1"), "currency")).toMatchObject({
      text: "#¡DIV/0!",
      error: { type: "DIV_BY_ZERO" },
    });
    engine.destroy();
  });
});

describe("numbers typed and shown the Spanish way (task 5.3)", () => {
  it("reads what people type: decimal commas, thousands dots, € and %", async () => {
    expect(engineInput("12,5 €")).toBe("12,5€");
    expect(engineInput(" 15 % ")).toBe("15%");
    expect(engineInput("12.5")).toBe("12,5");
    expect(engineInput("1.500")).toBe("1.500");
    expect(engineInput("−3,5")).toBe("-3,5");
    expect(engineInput("hola  ")).toBe("hola  ");
    expect(engineInput("=2×3")).toBe("=2*3");
    const engine = await sheet({
      A1: "12,5 €",
      A2: "1.234,5",
      A3: "15 %",
      A4: "12.5",
      A5: "1.500",
      A6: "15/03/2026",
      A7: "1.234,50 €",
    });
    expect(at(engine, "A1")).toMatchObject({ kind: "number", value: 12.5, hint: "currency" });
    expect(shown(engine, "A1")).toBe(`12,50${NBSP}€`);
    expect(at(engine, "A2")).toMatchObject({ value: 1234.5 });
    expect(shown(engine, "A3")).toBe(`15,00${NBSP}%`);
    expect(at(engine, "A4")).toMatchObject({ value: 12.5 });
    expect(at(engine, "A5")).toMatchObject({ value: 1500 });
    expect(shown(engine, "A6")).toBe("15/03/2026");
    expect(shown(engine, "A7")).toBe(`1.234,50${NBSP}€`);
    engine.destroy();
  });

  it("formats numbers, euros, percentages and dates with 2 decimals", () => {
    expect(formatNumber(1234.5, "number")).toBe("1.234,50");
    expect(formatNumber(-1234567.891, "number")).toBe("-1.234.567,89");
    expect(formatNumber(1234.5, "currency")).toBe(`1.234,50${NBSP}€`);
    expect(formatNumber(0.005, "currency")).toBe(`0,01${NBSP}€`);
    expect(formatNumber(0.155, "percent")).toBe(`15,50${NBSP}%`);
    expect(formatNumber(46096, "date")).toBe("15/03/2026");
    expect(formatNumber(0.1 + 0.2, "auto")).toBe("0,3");
    expect(formatNumber(1500, "auto")).toBe("1500");
    expect(formatNumber(-0.001, "number")).toBe("0,00");
  });
});

describe("addresses, blocks and keys", () => {
  it("names cells and blocks like a spreadsheet", () => {
    expect(columnName(0)).toBe("A");
    expect(columnName(26)).toBe("AA");
    expect(columnName(MAX_COLS - 1)).toBe("AZ");
    expect(parseCellName("b3")).toEqual({ row: 2, col: 1 });
    expect(parseCellName("A0")).toBeNull();
    expect(rectName(rectOf({ row: 4, col: 2 }, { row: 1, col: 1 }))).toBe("B2:C5");
    expect(parseRect(" c5 : b2 ")).toEqual({ top: 1, left: 1, bottom: 4, right: 2 });
    expect(rectName(parseRect("B3")!)).toBe("B3");
    expect(parseRect("B3:")).toBeNull();
    expect(parseRect("hola")).toBeNull();
  });

  it("moves with arrows, Home/End and pages without leaving the sheet", () => {
    const from = { row: 3, col: 2 };
    expect(moveTo("ArrowDown", false, from, 10, 5)).toEqual({ row: 4, col: 2 });
    expect(moveTo("ArrowLeft", true, from, 10, 5)).toEqual({ row: 3, col: 0 });
    expect(moveTo("End", false, from, 10, 5)).toEqual({ row: 3, col: 4 });
    expect(moveTo("Home", true, from, 10, 5)).toEqual({ row: 0, col: 0 });
    expect(moveTo("PageDown", false, from, 10, 5)).toEqual({ row: 9, col: 2 });
    expect(moveTo("ArrowUp", false, { row: 0, col: 0 }, 10, 5)).toEqual({ row: 0, col: 0 });
    expect(moveTo("Tab", false, from, 10, 5)).toBeNull();
  });
});

describe("the .ohoja file", () => {
  it("round-trips what was typed, the formats and the size", () => {
    const original = newSheet("Gastos");
    original.cells = { B2: "=SUMA(A1:A3)", A1: "12,5" };
    original.formats = { A1: "currency" };
    const text = serializeSheet(original);
    expect(text.indexOf('"A1"')).toBeLessThan(text.indexOf('"B2"'));
    expect(parseSheet(text)).toEqual({ ...original, cells: { A1: "12,5", B2: "=SUMA(A1:A3)" } });
  });

  it("refuses files that are not sheets and grows the grid to its cells", () => {
    const base = { format: "opendocx-ohoja", version: 1, id: "hoja-1" };
    const code = (value: unknown) => {
      try {
        parseSheet(typeof value === "string" ? value : JSON.stringify(value));
        return "ok";
      } catch (error) {
        return (error as { code?: string }).code;
      }
    };
    expect(code("no json")).toBe("odoc_invalid");
    expect(code({ ...base, format: "opendocx-odoc" })).toBe("odoc_invalid");
    expect(code({ ...base, version: 2 })).toBe("odoc_too_new");
    expect(code({ ...base, id: "../x" })).toBe("odoc_invalid");
    expect(code({ ...base, cells: { BA1: "x" } })).toBe("odoc_invalid");
    expect(code({ ...base, cells: { A1: 3 } })).toBe("odoc_invalid");
    expect(code({ ...base, formats: { A1: "raro" } })).toBe("odoc_invalid");
    expect(code(base)).toBe("ok");
    const big = parseSheet(JSON.stringify({ ...base, rows: 5, cols: 2, cells: { H70: "x" } }));
    expect([big.rows, big.cols]).toEqual([70, 8]);
    expect(parseSheet(JSON.stringify({ ...base, rows: 5000 })).rows).toBe(MAX_ROWS);
  });
});
