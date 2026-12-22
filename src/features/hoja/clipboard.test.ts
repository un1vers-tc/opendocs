import { describe, expect, it } from "vitest";
import { isSameText, parseTsv, pasteOver, toTsv, type Clip } from "./clipboard";
import { MAX_COLS, MAX_ROWS } from "./ohoja";

const at = (top: number, left: number, bottom = top, right = left) => ({ top, left, bottom, right });

describe("tab-separated text", () => {
  it("goes out and comes back as other spreadsheets write it", () => {
    const rows = [["Concepto", 'Tabla "A"'], ["dos\nlíneas", "a\tb"], ["", "12,50 €"]];
    expect(toTsv(rows)).toBe('Concepto\t"Tabla ""A"""\n"dos\nlíneas"\t"a\tb"\n\t12,50 €');
    expect(parseTsv(toTsv(rows))).toEqual(rows);
    // Excel ends every row with CRLF, the last one too.
    expect(parseTsv("1\t2\r\n3\t4\r\n")).toEqual([["1", "2"], ["3", "4"]]);
  });

  it("keeps a quote that does not wrap the whole cell", () => {
    expect(parseTsv('5" de tubo\t"sin cerrar')).toEqual([['5" de tubo', '"sin cerrar']]);
    expect(parseTsv('"a" y "b"')).toEqual([['"a" y "b"']]);
  });
});

describe("pasting", () => {
  /** C1 = A1+$B$1, in euros. */
  const clip = (cut = false): Clip => ({
    text: "3,00 €",
    from: { row: 0, col: 2 },
    raw: [["=A1+$B$1"]],
    formats: [["currency"]],
    cut,
  });

  it("moves relative references and fills a longer selection", () => {
    const done = pasteOver(at(1, 2, 3, 2), clip());
    expect(done.cells.map((c) => c.raw)).toEqual(["=A2+$B$1", "=A3+$B$1", "=A4+$B$1"]);
    expect(done.cells.every((c) => c.format === "currency")).toBe(true);
    expect(done.rect).toEqual(at(1, 2, 3, 2));
  });

  it("keeps the formula of a cut cell, and marks a reference that falls off the sheet", () => {
    expect(pasteOver(at(4, 4), clip(true)).cells[0]?.raw).toBe("=A1+$B$1");
    expect(pasteOver(at(0, 1), clip()).cells[0]?.raw).toBe("=#¡REF!+$B$1");
  });

  it("writes foreign text once from the first cell and keeps the formats there", () => {
    const done = pasteOver(at(0, 0, 0, 2), "a\tb\nc");
    expect(done.rect).toEqual(at(0, 0, 1, 1));
    expect(done.cells).toEqual([
      { row: 0, col: 0, raw: "a" },
      { row: 0, col: 1, raw: "b" },
      { row: 1, col: 0, raw: "c" },
      { row: 1, col: 1, raw: "" },
    ]);
  });

  it("says when the block does not fit in the largest sheet", () => {
    const done = pasteOver(at(MAX_ROWS - 1, MAX_COLS - 1), "a\tb\nc\td");
    expect(done.clipped).toBe(true);
    expect(done.cells).toHaveLength(1);
  });

  it("uses the block copied here only while the clipboard still has its text", () => {
    expect(isSameText(clip(), "3,00 €\r\n")).toBe(true);
    expect(isSameText(clip(), "otra cosa")).toBe(false);
    expect(isSameText(null, "")).toBe(false);
  });
});
