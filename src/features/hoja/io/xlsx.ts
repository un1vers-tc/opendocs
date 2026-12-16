/**
 * Opening an Excel workbook (.xlsx) as a sheet: one worksheet (the one that
 * was open in Excel), its values, its formulas with the Spanish names
 * (SUM → SUMA) and the number formats the sheet has (number, euros,
 * percentage, date). Read here, in the web view, with PizZip, like the
 * editor's .docx (calamine, planned in PLAN §2, does not give the number
 * formats, and the bytes would cross to Rust as a JSON array on Android).
 *
 * Safety: the zip directory is checked before anything is unzipped
 * (`zipTooBig`, the same limits as the .docx import); parts with a DTD are
 * refused; macros and other active content are never read and are not kept
 * (the sheet is saved as `.ohoja` and exported without them); formulas that
 * read other files or other sheets keep only their last value. The notes say
 * so in plain Spanish (index.ts).
 */
import PizZip from "pizzip";
import { ApiError } from "../../../lib/api/errors";
import { zipTooBig } from "../../../lib/export/template";
import { cellName, parseCellName } from "../address";
import type { FormatId } from "../format";
import { MAX_CELL_CHARS, MAX_COLS, MAX_ROWS, NEW_COLS, NEW_ROWS, newSheet, type OhojaSheet } from "../ohoja";
import { shiftFormula, toSpanishFormula, usesOtherSheets, type FormulaNames } from "./formulas";
import { numberCell, textCell } from "./values";

/** What the user is told after opening a file (index.ts turns it into words). */
export interface ImportNotes {
  /** The file had macros or other active content; they were left out. */
  macros: boolean;
  /** Formulas kept as their last value (other files or sheets, array formulas). */
  valuesOnly: number;
  /** Worksheets in the workbook, and the name of the one opened. */
  sheets: number;
  opened: string;
  /** Some cells were beyond MAX_ROWS × MAX_COLS. */
  cut: boolean;
}

export interface ImportedSheet {
  sheet: OhojaSheet;
  notes: ImportNotes;
}

const fail = (code: string) => new ApiError({ code });

// ------------------------------------------------------------ parts

function xml(zip: PizZip, path: string): Document | null {
  const text = zip.file(path)?.asText();
  if (!text) return null;
  // No DTDs: an .xlsx never needs one, and entities could blow up in memory.
  if (/<!DOCTYPE|<!ENTITY/i.test(text)) throw fail("import_damaged");
  const doc = new DOMParser().parseFromString(text, "application/xml");
  return doc.getElementsByTagName("parsererror").length > 0 ? null : doc;
}

/** Elements by local name, whatever the namespace (transitional or strict OOXML). */
const all = (node: Document | Element, name: string): Element[] => Array.from(node.getElementsByTagNameNS("*", name));
const first = (node: Document | Element, name: string): Element | undefined => all(node, name)[0];
/** An attribute by local name (`r:id` and `id` alike). */
function attr(element: Element, name: string): string | null {
  for (const a of Array.from(element.attributes)) if (a.localName === name) return a.value;
  return null;
}

/** "xl/" + "worksheets/sheet1.xml" → "xl/worksheets/sheet1.xml"; "/xl/…" is from the root. */
function resolve(from: string, target: string): string {
  const parts = target.startsWith("/") ? [] : from.split("/").slice(0, -1);
  for (const piece of target.replace(/^\//, "").split("/")) {
    if (piece === "..") parts.pop();
    else if (piece !== "." && piece !== "") parts.push(piece);
  }
  return parts.join("/");
}

interface Relationship {
  type: string;
  path: string;
}

/** The relationships of a part, by id (links to the outside are skipped). */
function relationships(zip: PizZip, part: string): Map<string, Relationship> {
  const slash = part.lastIndexOf("/");
  const relsPath = `${part.slice(0, slash + 1)}_rels/${part.slice(slash + 1)}.rels`;
  const doc = xml(zip, relsPath);
  const out = new Map<string, Relationship>();
  for (const rel of doc ? all(doc, "Relationship") : []) {
    const id = rel.getAttribute("Id");
    const target = rel.getAttribute("Target");
    if (!id || !target || rel.getAttribute("TargetMode") === "External") continue;
    out.set(id, { type: rel.getAttribute("Type") ?? "", path: resolve(part, target) });
  }
  return out;
}

const ofType = (rels: Map<string, Relationship>, suffix: string): string | undefined =>
  [...rels.values()].find((r) => r.type.endsWith(suffix))?.path;

/** Excel writes control characters as _x000D_. */
const unescape = (text: string) => text.replace(/_x([0-9A-Fa-f]{4})_/g, (_, hex: string) => String.fromCharCode(parseInt(hex, 16)));

/** Text of a shared or inline string (rich-text runs joined, phonetic guides left out). */
function stringText(item: Element): string {
  return unescape(
    all(item, "t")
      .filter((t) => t.parentElement?.localName !== "rPh")
      .map((t) => t.textContent ?? "")
      .join(""),
  );
}

// ------------------------------------------------------------ number formats

/** Excel's built-in number formats that the sheet can show. */
const BUILT_IN: Record<number, FormatId> = {
  2: "number",
  3: "number",
  4: "number",
  5: "currency",
  6: "currency",
  7: "currency",
  8: "currency",
  9: "percent",
  10: "percent",
  14: "date",
  15: "date",
  16: "date",
  17: "date",
  22: "date",
  37: "number",
  38: "number",
  39: "number",
  40: "number",
  44: "currency",
};

/** A format code ("#,##0.00 [$€-C0A]", "0.0%", "dd/mm/yyyy") → the closest format of the sheet. */
export function formatFromCode(code: string): FormatId {
  // Only the part for positive numbers; quoted text and escaped characters
  // count only for the euro sign; [colours] and [$€-C0A] locale tags too.
  const section = (code.split(";")[0] ?? "")
    .replace(/"([^"]*)"/g, (_, text: string) => (text.includes("€") ? "€" : ""))
    .replace(/\\(.)/g, (_, ch: string) => (ch === "€" ? "€" : ""))
    .replace(/\[\$([^\]-]*)[^\]]*\]/g, (_, symbol: string) => (symbol.includes("€") ? "€" : ""))
    .replace(/\[[^\]]*\]/g, "")
    .trim();
  if (section === "" || /^general$/i.test(section) || section === "@") return "auto";
  if (section.includes("€")) return "currency";
  if (section.includes("%")) return "percent";
  if (/[dy]/i.test(section) || /m{3,}/i.test(section)) return "date";
  if (/[hs]/i.test(section)) return "auto"; // times: the sheet shows dates only
  return /[#,]|\.0/.test(section) ? "number" : "auto";
}

/** Format of each cell style (the `s` of a cell is its index). */
function cellFormats(doc: Document | null): FormatId[] {
  if (!doc) return [];
  const custom = new Map<number, string>();
  for (const numFmt of all(doc, "numFmt")) {
    custom.set(Number(numFmt.getAttribute("numFmtId")), numFmt.getAttribute("formatCode") ?? "");
  }
  const xfs = first(doc, "cellXfs");
  return (xfs ? Array.from(xfs.children).filter((x) => x.localName === "xf") : []).map((xf) => {
    const id = Number(xf.getAttribute("numFmtId") ?? 0);
    const code = custom.get(id);
    return code !== undefined ? formatFromCode(code) : (BUILT_IN[id] ?? "auto");
  });
}

// ------------------------------------------------------------ the workbook

interface SheetRef {
  name: string;
  path: string;
}

/** The worksheets in tab order (chart sheets and hidden sheets left out) and the active tab. */
function worksheets(zip: PizZip, workbookPath: string, workbook: Document): { list: SheetRef[]; active: number } {
  const rels = relationships(zip, workbookPath);
  const list: SheetRef[] = [];
  let active = 0;
  const activeTab = Number(first(workbook, "workbookView")?.getAttribute("activeTab") ?? 0);
  all(workbook, "sheet").forEach((sheet, tab) => {
    const rel = rels.get(attr(sheet, "id") ?? "");
    if (!rel || !rel.type.endsWith("/worksheet") || !zip.file(rel.path)) return;
    if (sheet.getAttribute("state") === "hidden" || sheet.getAttribute("state") === "veryHidden") return;
    if (tab === activeTab) active = list.length;
    list.push({ name: sheet.getAttribute("name") ?? "", path: rel.path });
  });
  return { list, active };
}

/** Day 0 of workbooks made with "1904 dates" (old Mac Excel), in the usual day numbers. */
const DAYS_1904 = 1462;

function hasMacros(zip: PizZip, types: string): boolean {
  return (
    /macroEnabled|vbaProject|activeX/i.test(types) ||
    Object.keys(zip.files).some((name) => /(^|\/)(vbaProject\.bin|activeX\/|embeddings\/)/i.test(name))
  );
}

interface SharedFormula {
  formula: string;
  row: number;
  col: number;
}

/**
 * Reads an .xlsx. Throws `ApiError` (import_damaged, sheet_too_big).
 * `title` is used when the file has none in its properties.
 */
export function readXlsx(bytes: Uint8Array, title: string, names: FormulaNames): ImportedSheet {
  // An .xlsx is a ZIP; an old .xls renamed, or a file with a password, is not.
  if (bytes[0] !== 0x50 || bytes[1] !== 0x4b) throw fail("import_damaged");
  let zip: PizZip;
  try {
    zip = new PizZip(bytes);
  } catch {
    throw fail("import_damaged");
  }
  if (zipTooBig(zip)) throw fail("sheet_too_big");

  const types = zip.file("[Content_Types].xml")?.asText() ?? "";
  const workbookPath = ofType(relationships(zip, ""), "/officeDocument") ?? "xl/workbook.xml";
  const workbook = xml(zip, workbookPath);
  if (!workbook) throw fail("import_damaged");
  const { list, active } = worksheets(zip, workbookPath, workbook);
  const picked = list[active];
  if (!picked) throw fail("import_damaged");
  const sheetDoc = xml(zip, picked.path);
  if (!sheetDoc) throw fail("import_damaged");

  const rels = relationships(zip, workbookPath);
  const sharedDoc = xml(zip, ofType(rels, "/sharedStrings") ?? "xl/sharedStrings.xml");
  const shared = sharedDoc ? all(sharedDoc, "si").map(stringText) : [];
  const formats = cellFormats(xml(zip, ofType(rels, "/styles") ?? "xl/styles.xml"));
  const pr = first(workbook, "workbookPr")?.getAttribute("date1904");
  const dayShift = pr === "1" || pr === "true" ? DAYS_1904 : 0;

  const core = xml(zip, "docProps/core.xml");
  const docTitle = core ? first(core, "title")?.textContent?.trim() : "";
  const sheet = newSheet((docTitle || title).slice(0, 200));
  const notes: ImportNotes = {
    macros: hasMacros(zip, types),
    valuesOnly: 0,
    sheets: list.length,
    opened: picked.name,
    cut: false,
  };

  // Shared formulas: the first cell holds the formula, the others point to it.
  const sharedFormulas = new Map<string, SharedFormula>();
  for (const f of all(sheetDoc, "f")) {
    const cell = f.parentElement ? parseCellName(f.parentElement.getAttribute("r") ?? "") : null;
    const si = f.getAttribute("si");
    if (f.getAttribute("t") === "shared" && si !== null && cell && f.textContent) {
      sharedFormulas.set(si, { formula: f.textContent, ...cell });
    }
  }

  let lastRow = -1;
  let lastCol = -1;
  let rowIndex = -1;
  for (const row of all(sheetDoc, "row")) {
    rowIndex = row.hasAttribute("r") ? Number(row.getAttribute("r")) - 1 : rowIndex + 1;
    let colIndex = -1;
    for (const c of Array.from(row.children).filter((e) => e.localName === "c")) {
      const at = parseCellName(c.getAttribute("r") ?? "");
      const r = at?.row ?? rowIndex;
      colIndex = at?.col ?? colIndex + 1;
      if (r >= MAX_ROWS || colIndex >= MAX_COLS) {
        if (c.children.length > 0) notes.cut = true;
        continue;
      }
      const raw = cellContent(c, r, colIndex);
      if (raw === null) continue;
      const name = cellName(r, colIndex);
      sheet.cells[name] = raw.text.slice(0, MAX_CELL_CHARS);
      if (raw.format !== "auto") sheet.formats[name] = raw.format;
      lastRow = Math.max(lastRow, r);
      lastCol = Math.max(lastCol, colIndex);
    }
  }
  sheet.rows = Math.min(Math.max(lastRow + 1, NEW_ROWS), MAX_ROWS);
  sheet.cols = Math.min(Math.max(lastCol + 1, NEW_COLS), MAX_COLS);
  return { sheet, notes };

  /** What to type in the sheet for one `<c>`, or null if it has nothing. */
  function cellContent(c: Element, row: number, col: number): { text: string; format: FormatId } | null {
    const format = formats[Number(c.getAttribute("s") ?? 0)] ?? "auto";
    const type = c.getAttribute("t") ?? "n";
    const v = Array.from(c.children).find((e) => e.localName === "v")?.textContent ?? null;
    const f = Array.from(c.children).find((e) => e.localName === "f");
    if (f) {
      const kind = f.getAttribute("t") ?? "normal";
      let formula = f.textContent ?? "";
      if (kind === "shared" && formula === "") {
        const master = sharedFormulas.get(f.getAttribute("si") ?? "");
        formula = master ? shiftFormula(master.formula, row - master.row, col - master.col) : "";
      }
      if (formula !== "" && (kind === "normal" || kind === "shared") && !usesOtherSheets(formula, picked!.name)) {
        return { text: toSpanishFormula(formula, names), format };
      }
      notes.valuesOnly++;
    }
    switch (type) {
      case "s": {
        const text = shared[Number(v)];
        return text ? { text: textCell(text), format: "auto" } : null;
      }
      case "inlineStr": {
        const is = Array.from(c.children).find((e) => e.localName === "is");
        const text = is ? stringText(is) : "";
        return text ? { text: textCell(text), format: "auto" } : null;
      }
      case "str":
        return v ? { text: textCell(unescape(v)), format: "auto" } : null;
      case "b":
        return v === null ? null : { text: toSpanishFormula(v === "1" ? "TRUE()" : "FALSE()", names), format: "auto" };
      case "e":
        return null;
      case "d": {
        const time = v ? Date.parse(v) : NaN;
        if (Number.isNaN(time)) return null;
        const days = Math.floor((time - Date.UTC(1899, 11, 30)) / 86_400_000);
        return { text: numberCell(days, "date"), format: "date" };
      }
      default: {
        if (v === null || v.trim() === "") return null;
        const value = Number(v);
        if (!Number.isFinite(value)) return null;
        return { text: numberCell(format === "date" ? value + dayShift : value, format), format };
      }
    }
  }
}
