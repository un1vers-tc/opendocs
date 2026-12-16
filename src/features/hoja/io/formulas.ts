/**
 * Formulas between the sheet and .xlsx files. The sheet writes them the
 * Spanish way (`=SUMA(B2:B4;1,5)`: Spanish names, `;` between arguments,
 * decimal comma); an .xlsx file always holds them the English way
 * (`SUM(B2:B4,1.5)`), whatever the language of Excel or LibreOffice.
 *
 * The names come from HyperFormula's own Spanish pack (the one the engine
 * uses), so both always agree. Text in quotes, sheet names in quotes,
 * `[…]` and `{…}` are copied untouched.
 */
import { parseCellName, columnName } from "../address";

export interface FormulaNames {
  /** English (canonical) → Spanish, e.g. SUM → SUMA. */
  spanish: ReadonlyMap<string, string>;
  /** Spanish → English, e.g. PROMEDIO → AVERAGE. */
  english: ReadonlyMap<string, string>;
  /** Error literals: #DIV/0! → #¡DIV/0! and back. */
  spanishErrors: ReadonlyMap<string, string>;
  englishErrors: ReadonlyMap<string, string>;
}

/** Error codes as Excel writes them, by the engine's error type. */
export const ENGLISH_ERRORS: Readonly<Record<string, string>> = {
  DIV_BY_ZERO: "#DIV/0!",
  NA: "#N/A",
  NAME: "#NAME?",
  NUM: "#NUM!",
  REF: "#REF!",
  VALUE: "#VALUE!",
};

interface Pack {
  functions: Record<string, string>;
  errors: Record<string, string>;
}

/** The names of the pure maps from a language pack (tests pass it directly). */
export function namesFrom(pack: Pack): FormulaNames {
  const spanish = new Map(Object.entries(pack.functions).map(([en, es]) => [en.toUpperCase(), es.toUpperCase()]));
  const english = new Map([...spanish].map(([en, es]) => [es, en]));
  const spanishErrors = new Map<string, string>();
  const englishErrors = new Map<string, string>();
  for (const [type, code] of Object.entries(ENGLISH_ERRORS)) {
    const es = pack.errors[type];
    if (!es) continue;
    spanishErrors.set(code, es);
    englishErrors.set(es, code);
  }
  return { spanish, english, spanishErrors, englishErrors };
}

let loaded: Promise<FormulaNames> | null = null;

/** HyperFormula's Spanish pack, loaded once (it is already there once a sheet has opened). */
export function loadFormulaNames(): Promise<FormulaNames> {
  loaded ??= import("hyperformula/i18n/languages/esES").then(({ default: esES }) => namesFrom(esES as Pack));
  return loaded;
}

type Direction = "toSpanish" | "toEnglish";

const IDENT_START = /[\p{L}_\\]/u;
const IDENT_PART = /[\p{L}\p{N}_.\\]/u;
const DIGIT = /[0-9]/;
/** Prefixes Excel adds to newer functions; the engine does not use them. */
const EXCEL_PREFIX = /^(?:_xlfn\.|_xlws\.|_xludf\.)+/i;

/** Index after the quoted part that starts at `start` (`""` / `''` are escapes). */
function quotedEnd(text: string, start: number, quote: string): number {
  let i = start + 1;
  while (i < text.length) {
    if (text[i] === quote) {
      if (text[i + 1] === quote) i += 2;
      else return i + 1;
    } else i++;
  }
  return text.length;
}

/** Index after the bracket that closes the one at `start` (nested `[…]` in table references). */
function bracketEnd(text: string, start: number, open: string, close: string): number {
  let depth = 0;
  for (let i = start; i < text.length; i++) {
    if (text[i] === open) depth++;
    else if (text[i] === close && --depth === 0) return i + 1;
  }
  return text.length;
}

function translate(formula: string, direction: Direction, names: FormulaNames): string {
  const toSpanish = direction === "toSpanish";
  const [argFrom, argTo, decFrom, decTo] = toSpanish ? [",", ";", ".", ","] : [";", ",", ",", "."];
  const functions = toSpanish ? names.spanish : names.english;
  const errors = toSpanish ? names.spanishErrors : names.englishErrors;
  let out = "";
  let i = 0;
  while (i < formula.length) {
    const ch = formula[i]!;
    if (ch === '"' || ch === "'") {
      const end = quotedEnd(formula, i, ch);
      out += formula.slice(i, end);
      i = end;
    } else if (ch === "[" || ch === "{") {
      const end = bracketEnd(formula, i, ch, ch === "[" ? "]" : "}");
      out += formula.slice(i, end);
      i = end;
    } else if (ch === "#") {
      const code = [...errors.keys()].find((c) => formula.startsWith(c, i));
      out += code ? errors.get(code) : ch;
      i += code ? code.length : 1;
    } else if (IDENT_START.test(ch)) {
      let end = i + 1;
      while (end < formula.length && IDENT_PART.test(formula[end]!)) end++;
      const word = formula.slice(i, end);
      if (formula[end] === "(") {
        const bare = word.replace(EXCEL_PREFIX, "").toUpperCase();
        out += functions.get(bare) ?? (toSpanish ? bare : word);
      } else if (toSpanish && /^(TRUE|FALSE)$/i.test(word) && formula[end] !== "!") {
        // Excel's TRUE and FALSE values are functions in the engine: VERDADERO().
        out += `${functions.get(word.toUpperCase()) ?? word.toUpperCase()}()`;
      } else {
        out += word;
      }
      i = end;
    } else if (DIGIT.test(ch) || (ch === decFrom && DIGIT.test(formula[i + 1] ?? ""))) {
      let end = i;
      while (end < formula.length && DIGIT.test(formula[end]!)) end++;
      let number = formula.slice(i, end);
      if (formula[end] === decFrom && DIGIT.test(formula[end + 1] ?? "")) {
        const start = ++end;
        while (end < formula.length && DIGIT.test(formula[end]!)) end++;
        number += decTo + formula.slice(start, end);
      }
      const exponent = /^[eE][+-]?\d+/.exec(formula.slice(end));
      if (exponent) {
        number += exponent[0];
        end += exponent[0].length;
      }
      out += number;
      i = end;
    } else {
      out += ch === argFrom ? argTo : ch;
      i++;
    }
  }
  return out;
}

/** «=SUMA(B2:B4;1,5)» → «SUM(B2:B4,1.5)» (no `=`, as in the file). Also takes `×` `÷` `−`. */
export function toEnglishFormula(raw: string, names: FormulaNames): string {
  const body = raw.replace(/^=/, "");
  const plain = body
    .split('"')
    .map((part, index) => (index % 2 === 0 ? part.replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-") : part))
    .join('"');
  return translate(plain, "toEnglish", names);
}

/** «SUM(B2:B4,1.5)» (as in the file, `_xlfn.` prefixes allowed) → «=SUMA(B2:B4;1,5)». */
export function toSpanishFormula(formula: string, names: FormulaNames): string {
  return `=${translate(formula.replace(/^=/, ""), "toSpanish", names)}`;
}

/** Parts of a formula outside quotes (text, sheet names) and brackets. */
function outsideQuotes(formula: string): string {
  let out = "";
  let i = 0;
  while (i < formula.length) {
    const ch = formula[i]!;
    if (ch === '"' || ch === "'") {
      i = quotedEnd(formula, i, ch);
      out += " ";
    } else {
      out += ch;
      i++;
    }
  }
  return out;
}

/**
 * True if an English formula reads another sheet or another file
 * (`Hoja2!A1`, `[1]Hoja1!A1`, `'C:\otro.xlsx'!A1`). The sheet opens alone,
 * so such a formula cannot work here. `sheet` is the name of the sheet
 * being opened: `Hoja1!A1` inside Hoja1 itself is fine.
 */
export function usesOtherSheets(formula: string, sheet: string): boolean {
  const quotedSelf = `'${sheet.replace(/'/g, "''")}'!`;
  const self = new RegExp(`(^|[^\\p{L}\\p{N}_.])${sheet.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}!`, "gu");
  const own = formula.split(quotedSelf).join("").replace(self, "$1");
  const bare = outsideQuotes(own);
  return bare.includes("!") || /\[\d+\]/.test(bare);
}

/**
 * Moves the relative references of a formula by `rows` and `cols` (Excel's
 * shared formulas store the formula once, for the first cell). `$` keeps a
 * row or column fixed. A reference moved off the sheet becomes `#REF!`.
 */
export function shiftFormula(formula: string, rows: number, cols: number): string {
  const shift = (part: string) =>
    part.replace(
      /(^|[^A-Za-z0-9_.$])(\$?)([A-Za-z]{1,3})(\$?)(\d{1,7})(?![A-Za-z0-9_.(])/g,
      (_match, before: string, colFixed: string, letters: string, rowFixed: string, digits: string) => {
        const cell = parseCellName(`${letters}${digits}`);
        if (!cell) return _match;
        const row = rowFixed ? cell.row : cell.row + rows;
        const col = colFixed ? cell.col : cell.col + cols;
        if (row < 0 || col < 0) return `${before}#REF!`;
        return `${before}${colFixed}${columnName(col)}${rowFixed}${row + 1}`;
      },
    );
  let out = "";
  let i = 0;
  let start = 0;
  while (i < formula.length) {
    const ch = formula[i]!;
    if (ch === '"' || ch === "'") {
      out += shift(formula.slice(start, i));
      const end = quotedEnd(formula, i, ch);
      out += formula.slice(i, end);
      i = start = end;
    } else i++;
  }
  return out + shift(formula.slice(start));
}
