import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import PizZip from "pizzip";
import { beforeAll, describe, expect, it } from "vitest";
import { ApiError } from "../../../lib/api/errors";
import { MAX_PARTS } from "../../../lib/export/template";
import { cellName, parseCellName } from "../address";
import { createEngine, type SheetEngine } from "../engine";
import type { FormatId } from "../format";
import { buildCsv, csvBytes, decodeCsv, detectSeparator, parseCsv } from "./csv";
import { loadFormulaNames, shiftFormula, toEnglishFormula, toSpanishFormula, usesOtherSheets } from "./formulas";
import { importNotesText, readCsv } from "./index";
import { csvRows, xlsxModel, type SheetSource } from "./model";
import { formatFromCode, readXlsx } from "./xlsx";

const FIXTURES = join(__dirname, "../../../../tests/fixtures/hoja");
const names = await loadFormulaNames();

/** An invented sheet: every number has its format chosen, so it comes back exactly. */
const GASTOS: { cells: Record<string, string>; formats: Record<string, FormatId> } = {
  cells: {
    A1: "Concepto",
    B1: "Importe",
    C1: "IVA",
    D1: "Fecha",
    A2: "Libros",
    B2: "45,9",
    C2: "21 %",
    D2: "15/09/2026",
    A3: "Transporte",
    B3: "20",
    C3: "10 %",
    D3: "16/09/2026",
    A4: "Material",
    B4: "12,35",
    C4: "21 %",
    A5: "Comida",
    B5: "31,5",
    A6: "Total",
    B6: "=SUMA(B2:B5)",
    A7: "Media",
    B7: "=PROMEDIO(B2:B5)",
    A8: "¿Mucho?",
    B8: '=SI(B6>100;"mucho";"poco")',
    A9: "Con IVA",
    B9: "=B6*1,5",
  },
  formats: {
    B2: "currency",
    B3: "currency",
    B4: "currency",
    B5: "currency",
    B6: "currency",
    B7: "currency",
    B9: "currency",
    C2: "percent",
    C3: "percent",
    C4: "percent",
    D2: "date",
    D3: "date",
  },
};

async function engineFor(cells: Record<string, string>): Promise<SheetEngine> {
  return createEngine(20, 8, new Map(Object.entries(cells)), cellName);
}

async function sourceFor(sheet: typeof GASTOS, title = "Gastos de septiembre"): Promise<SheetSource> {
  const engine = await engineFor(sheet.cells);
  return {
    title,
    cells: new Map(Object.entries(sheet.cells)),
    formats: new Map(Object.entries(sheet.formats)),
    get: (row, col) => engine.get(row, col),
  };
}

// The engine is big: load it once, before the timed tests.
beforeAll(async () => (await engineFor({})).destroy(), 60_000);

const value = (engine: SheetEngine, name: string) => {
  const { row, col } = parseCellName(name)!;
  return engine.get(row, col);
};

describe("formula names, Spanish ↔ English (task 5.4)", () => {
  it("reads the English formulas of a file with the Spanish names", () => {
    expect(toSpanishFormula("SUM(B2:B4)", names)).toBe("=SUMA(B2:B4)");
    expect(toSpanishFormula("AVERAGE(A1,B1)*1.21", names)).toBe("=PROMEDIO(A1;B1)*1,21");
    expect(toSpanishFormula('IF(A1>0.5,"a,b;c.d",TRUE)', names)).toBe('=SI(A1>0,5;"a,b;c.d";VERDADERO())');
    expect(toSpanishFormula("_xlfn.XLOOKUP(1,A:A,B:B)", names)).toBe("=BUSCARX(1;A:A;B:B)");
    expect(toSpanishFormula("YEAR(TODAY())+.5", names)).toBe("=AÑO(HOY())+,5");
    expect(toSpanishFormula("IFERROR(1/0,#N/A)", names)).toBe("=SI.ERROR(1/0;#N/D)");
    expect(toSpanishFormula("'Hoja, 2'!A1+1.5E+3", names)).toBe("='Hoja, 2'!A1+1,5E+3");
  });

  it("writes the sheet's formulas the English way", () => {
    expect(toEnglishFormula("=suma(B2:B4;1,5)", names)).toBe("SUM(B2:B4,1.5)");
    expect(toEnglishFormula('=SI(B2>10;"sí, 1,5";"no")', names)).toBe('IF(B2>10,"sí, 1,5","no")');
    expect(toEnglishFormula("=B2×1,21÷2−1", names)).toBe("B2*1.21/2-1");
    expect(toEnglishFormula("=AÑO(HOY())", names)).toBe("YEAR(TODAY())");
    expect(toEnglishFormula("=SI.ERROR(A1;#N/D)", names)).toBe("IFERROR(A1,#N/A)");
    // English names typed in the sheet stay as they are.
    expect(toEnglishFormula("=SUM(A1;A2)", names)).toBe("SUM(A1,A2)");
  });

  it("goes there and back without changes", () => {
    for (const formula of ["=SUMA(B2:B5)", "=PROMEDIO(B2:B5)", '=SI(B6>100;"mucho";"poco")', "=B6*1,21", "=CONTAR.SI(A1:A9;\">0\")"]) {
      expect(toSpanishFormula(toEnglishFormula(formula, names), names)).toBe(formula);
    }
  });

  it("moves shared formulas and spots other sheets and files", () => {
    expect(shiftFormula("SUM(A1:B$2)*$C3", 2, 1)).toBe("SUM(B3:C$2)*$C5");
    expect(shiftFormula('LOG10(A1)&"A1"', 1, 1)).toBe('LOG10(B2)&"A1"');
    expect(shiftFormula("A2-B2", -2, 0)).toBe("#REF!-#REF!");
    expect(usesOtherSheets("Hoja2!A1+1", "Hoja1")).toBe(true);
    expect(usesOtherSheets("[1]Hoja1!A1", "Hoja1")).toBe(true);
    expect(usesOtherSheets("'Mis gastos'!A1+A2", "Mis gastos")).toBe(false);
    expect(usesOtherSheets('Hoja1!A1&"!"', "Hoja1")).toBe(false);
  });
});

describe("CSV (task 5.4)", () => {
  it("opens `;`, BOM and decimal commas, and the engine reads the numbers", async () => {
    const bytes = readFileSync(join(FIXTURES, "gastos.csv"));
    expect([...bytes.subarray(0, 3)]).toEqual([0xef, 0xbb, 0xbf]);
    const text = decodeCsv(bytes);
    expect(detectSeparator(text)).toBe(";");
    const { sheet } = readCsv(bytes, "gastos");
    expect(sheet.cells).toMatchObject({ A1: "Concepto", B1: "Importe", A2: "Cañas y raíles", B2: "1234,5", A3: 'Tornillos "largos"; caja' });
    // A formula in a CSV stays text.
    expect(sheet.cells.A5).toBe("'=1+1");
    const engine = await engineFor(sheet.cells);
    expect(value(engine, "B2")).toMatchObject({ kind: "number", value: 1234.5 });
    expect(value(engine, "B4")).toMatchObject({ kind: "number", value: 0.21, hint: "percent" });
    expect(value(engine, "A5")).toEqual({ kind: "text", value: "=1+1" });
    // Old Windows files and commas.
    expect(decodeCsv(new Uint8Array([0x41, 0xf1, 0x6f]))).toBe("Año");
    expect(parseCsv('a,"1,5"\r\nb,2', detectSeparator('a,"1,5"\r\nb,2'))).toEqual([["a", "1,5"], ["b", "2"]]);
  });

  it("exports values with decimal commas, `;` or `,`, with or without BOM", async () => {
    const rows = csvRows(await sourceFor(GASTOS));
    expect(rows[0]).toEqual(["Concepto", "Importe", "IVA", "Fecha"]);
    expect(rows[1]).toEqual(["Libros", "45,90", "21%", "15/09/2026"]);
    expect(rows[5]).toEqual(["Total", "109,75", "", ""]);
    expect(rows[7]).toEqual(["¿Mucho?", "mucho", "", ""]);
    expect(rows[8]?.[1]).toBe("164,63");
    const semi = buildCsv([["Tornillos; caja", "1,5"], ["=HACK()", "-3 sacos"]], ";");
    expect(semi).toBe('"Tornillos; caja";1,5\r\n=HACK();-3 sacos\r\n');
    expect(buildCsv([["a", "1,5"]], ",")).toBe('a,"1,5"\r\n');
    expect([...csvBytes("ñ", true)]).toEqual([0xef, 0xbb, 0xbf, 0xc3, 0xb1]);
    expect([...csvBytes("ñ", false)]).toEqual([0xc3, 0xb1]);
    // Text that a spreadsheet would run as a formula gets a ' in front.
    const source = await sourceFor({ cells: { A1: "'=HACK()", A2: "'-3 sacos", A3: "-3" }, formats: {} });
    expect(csvRows(source).map((r) => r[0])).toEqual(["'=HACK()", "'-3 sacos", "-3"]);
  });
});

describe("xlsx (task 5.4)", () => {
  it("round trip: sheet → model → .xlsx (Rust) → the same sheet", async () => {
    const model = xlsxModel(await sourceFor(GASTOS), names);
    const modelPath = join(FIXTURES, "gastos-modelo.json");
    // The Rust test builds the .xlsx from this model (crates/export/src/sheet.rs).
    if (process.env.OPENDOCX_UPDATE_FIXTURES || !existsSync(modelPath)) {
      const lines = model.cells.map((cell) => `    ${JSON.stringify(cell)}`).join(",\n");
      writeFileSync(modelPath, `{\n  "title": ${JSON.stringify(model.title)},\n  "cells": [\n${lines}\n  ]\n}\n`);
    }
    expect(model).toEqual(JSON.parse(readFileSync(modelPath, "utf8")));
    expect(model.cells.find((c) => c.row === 5 && c.col === 1)).toEqual({
      row: 5,
      col: 1,
      format: "currency",
      value: { kind: "formula", formula: "SUM(B2:B5)", result: { kind: "number", value: 109.75 } },
    });

    for (const file of ["gastos-exportado.xlsx", "gastos-libreoffice.xlsx"]) {
      const { sheet, notes } = readXlsx(readFileSync(join(FIXTURES, file)), "x", names);
      expect(sheet.title).toBe("Gastos de septiembre");
      expect(sheet.cells).toEqual(GASTOS.cells);
      expect(sheet.formats).toEqual(GASTOS.formats);
      expect(importNotesText(notes)).toEqual([]);
    }
  });

  it("maps number formats", () => {
    expect(formatFromCode('#,##0.00\\ "€"')).toBe("currency");
    expect(formatFromCode("#,##0.00 [$€-C0A];[RED]-#,##0.00 [$€-C0A]")).toBe("currency");
    expect(formatFromCode("0.0%")).toBe("percent");
    expect(formatFromCode("DD/MM/YYYY")).toBe("date");
    expect(formatFromCode("[$-C0A]d mmmm yyyy")).toBe("date");
    expect(formatFromCode("#,##0.00")).toBe("number");
    expect(formatFromCode("[$$-409]#,##0.00")).toBe("number");
    expect(formatFromCode("h:mm")).toBe("auto");
    expect(formatFromCode("General")).toBe("auto");
  });

  it("opens an Excel-style workbook: shared formulas, macros and links left out", () => {
    const { sheet, notes } = readXlsx(excelLike(), "presupuesto", names);
    expect(sheet.title).toBe("presupuesto");
    expect(sheet.cells).toEqual({
      A1: "Partida",
      B1: "Precio",
      A2: "Pladur",
      B2: "1234,5",
      C2: "=B2*1,21",
      A3: "'001",
      B3: "10",
      C3: "=B3*1,21",
      D3: "=BUSCARX(1;A:A;B:B)",
      A4: "Total",
      B4: "=SUMA(B2:B3)",
      C4: "=VERDADERO()",
      D4: "99",
      E4: "7",
      A5: "15 %",
      B5: "31/12/2026",
    });
    expect(sheet.formats).toEqual({ B2: "currency", B3: "currency", B4: "currency", C2: "currency", C3: "currency", A5: "percent", B5: "date" });
    expect(notes).toEqual({ macros: true, valuesOnly: 2, sheets: 2, opened: "Obra", cut: true });
    expect(importNotesText(notes)).toHaveLength(4);
  });

  it("refuses zip bombs before unzipping, and files that are not .xlsx", () => {
    const tooBig = new ApiError({ code: "sheet_too_big" });
    const many = new PizZip();
    for (let i = 0; i <= MAX_PARTS; i++) many.file(`x/${i}.xml`, "");
    expect(() => readXlsx(many.generate({ type: "uint8array" }), "x", names)).toThrow(tooBig);

    // One part that claims 2 GB once unzipped (central directory and local header).
    const bomb = new PizZip();
    bomb.file("[Content_Types].xml", "<Types/>");
    const bytes = bomb.generate({ type: "uint8array", compression: "DEFLATE" });
    const view = new DataView(bytes.buffer);
    for (let i = 0; i < bytes.length - 4; i++) {
      if (view.getUint32(i, true) === 0x02014b50) view.setUint32(i + 24, 0x7fffffff, true);
      if (view.getUint32(i, true) === 0x04034b50) view.setUint32(i + 22, 0x7fffffff, true);
    }
    expect(() => readXlsx(bytes, "x", names)).toThrow(tooBig);

    const damaged = new ApiError({ code: "import_damaged" });
    expect(() => readXlsx(new Uint8Array([0xd0, 0xcf, 0x11, 0xe0]), "x", names)).toThrow(damaged);
    const dtd = new PizZip();
    dtd.file("_rels/.rels", '<!DOCTYPE x [<!ENTITY a "a">]><Relationships/>');
    expect(() => readXlsx(dtd.generate({ type: "uint8array" }), "x", names)).toThrow(damaged);
  });
});

/** An invented workbook written the way Excel writes it. */
function excelLike(): Uint8Array {
  const zip = new PizZip();
  const ns = 'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"';
  const r = 'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"';
  const rel = (id: string, type: string, target: string, external = false) =>
    `<Relationship Id="${id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/${type}" Target="${target}"${external ? ' TargetMode="External"' : ""}/>`;
  zip.file(
    "[Content_Types].xml",
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/workbook.xml" ContentType="application/vnd.ms-excel.sheet.macroEnabled.main+xml"/></Types>',
  );
  zip.file("_rels/.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${rel("rId1", "officeDocument", "xl/workbook.xml")}</Relationships>`);
  zip.file(
    "xl/workbook.xml",
    `<workbook ${ns} ${r}><bookViews><workbookView activeTab="1"/></bookViews><sheets><sheet name="Notas" sheetId="1" r:id="rId2"/><sheet name="Obra" sheetId="2" r:id="rId1"/></sheets></workbook>`,
  );
  zip.file(
    "xl/_rels/workbook.xml.rels",
    `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${rel("rId1", "worksheet", "worksheets/sheet1.xml")}${rel("rId2", "worksheet", "/xl/worksheets/sheet2.xml")}${rel("rId3", "sharedStrings", "sharedStrings.xml")}${rel("rId4", "styles", "styles.xml")}${rel("rId5", "externalLink", "externalLinks/externalLink1.xml")}</Relationships>`,
  );
  zip.file(
    "xl/sharedStrings.xml",
    `<sst ${ns}><si><t>Partida</t></si><si><r><t>Pre</t></r><r><rPr><b/></rPr><t>cio</t></r><rPh><t>x</t></rPh></si><si><t>Pladur</t></si><si><t>001</t></si></sst>`,
  );
  zip.file(
    "xl/styles.xml",
    `<styleSheet ${ns}><numFmts count="1"><numFmt numFmtId="164" formatCode="#,##0.00\\ [$€-C0A]"/></numFmts><cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="9"/><xf numFmtId="14"/></cellXfs></styleSheet>`,
  );
  zip.file(
    "xl/worksheets/sheet1.xml",
    `<worksheet ${ns}><sheetData>
      <row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>
      <row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2" s="1"><v>1234.5</v></c><c r="C2" s="1"><f t="shared" ref="C2:C3" si="0">B2*1.21</f><v>1493.745</v></c></row>
      <row r="3"><c r="A3" t="s"><v>3</v></c><c r="B3" s="1"><v>10</v></c><c r="C3" s="1"><f t="shared" si="0"/><v>12.1</v></c><c r="D3"><f>_xlfn.XLOOKUP(1,A:A,B:B)</f><v>0</v></c></row>
      <row r="4"><c r="A4" t="inlineStr"><is><t>Total</t></is></c><c r="B4" s="1"><f>SUM(B2:B3)</f><v>1244.5</v></c><c r="C4" t="b"><f>TRUE</f><v>1</v></c><c r="D4"><f>[1]Hoja1!A1</f><v>99</v></c><c r="E4"><f>Notas!A1+1</f><v>7</v></c></row>
      <row r="5"><c r="A5" s="2"><v>0.15</v></c><c r="B5" s="3"><v>46387</v></c><c r="BA5"><v>1</v></c></row>
    </sheetData></worksheet>`,
  );
  zip.file("xl/worksheets/sheet2.xml", `<worksheet ${ns}><sheetData><row r="1"><c r="A1"><v>6</v></c></row></sheetData></worksheet>`);
  zip.file("xl/vbaProject.bin", "macros");
  return zip.generate({ type: "uint8array" });
}
