/**
 * Copying, cutting and pasting blocks of cells. The system clipboard carries
 * what the cells show as tab-separated text, the way Excel and LibreOffice do
 * it, so blocks go to and come from other programs. Inside opendocx the
 * formulas and formats are kept too (`Clip`), while the clipboard still holds
 * the text that was copied here.
 */
import type { Cell, Rect } from "./address";
import type { FormatId } from "./format";
import { shiftFormula } from "./io/formulas";
import { MAX_COLS, MAX_ROWS } from "./ohoja";

/** The block copied last in this sheet. */
export interface Clip {
  /** What went to the system clipboard: if it is still there, this clip is used. */
  text: string;
  /** Top left cell it was copied from: formulas move relative to it. */
  from: Cell;
  raw: string[][];
  formats: FormatId[][];
  /** Cut: the formulas keep pointing at the same cells. */
  cut: boolean;
}

export interface PastedCell {
  row: number;
  col: number;
  raw: string;
  /** Undefined: the cell keeps its format (text from another program). */
  format?: FormatId;
}

export interface Pasted {
  cells: PastedCell[];
  /** The block that was written. */
  rect: Rect;
  /** Part of it did not fit in the largest sheet. */
  clipped: boolean;
}

/** Rows of cells as tab-separated text; a cell with tabs, quotes or line breaks is quoted. */
export function toTsv(rows: readonly (readonly string[])[]): string {
  return rows
    .map((row) => row.map((cell) => (/[\t\n\r"]/.test(cell) ? `"${cell.replace(/"/g, '""')}"` : cell)).join("\t"))
    .join("\n");
}

/** Tab-separated text (from Excel, LibreOffice, a web table…) as rows of cells. */
export function parseTsv(text: string): string[][] {
  const source = text.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  const rows: string[][] = [[]];
  let i = 0;
  while (i <= source.length) {
    let cell = "";
    if (source[i] === '"') {
      const end = closingQuote(source, i);
      if (end > 0) {
        cell = source.slice(i + 1, end).replace(/""/g, '"');
        i = end + 1;
      }
    }
    while (i < source.length && source[i] !== "\t" && source[i] !== "\n") cell += source[i++];
    rows[rows.length - 1]!.push(cell);
    if (source[i] === "\n") rows.push([]);
    i++;
  }
  return rows;
}

/** Index of the quote that closes the one at `start`, only if the cell ends there; else -1. */
function closingQuote(text: string, start: number): number {
  for (let i = start + 1; i < text.length; i++) {
    if (text[i] !== '"') continue;
    if (text[i + 1] === '"') i++;
    else return i + 1 === text.length || text[i + 1] === "\t" || text[i + 1] === "\n" ? i : -1;
  }
  return -1;
}

/** Line breaks do not depend on the system the text passed through. */
const plain = (text: string) => text.replace(/\r\n?/g, "\n").replace(/\n$/, "");

/** True while the system clipboard still holds what `clip` put there. */
export function isSameText(clip: Clip | null, text: string): clip is Clip {
  return clip !== null && plain(clip.text) === plain(text);
}

/**
 * The cells to write when pasting over `target`. A selection that is an exact
 * multiple of the block is filled with it (one cell copied over a column);
 * otherwise the block is written once from the selection's first cell.
 */
export function pasteOver(target: Rect, source: Clip | string): Pasted {
  const clip = typeof source === "string" ? null : source;
  const raw = clip ? clip.raw : parseTsv(source as string);
  const height = raw.length;
  const width = Math.max(1, ...raw.map((row) => row.length));
  const targetRows = target.bottom - target.top + 1;
  const targetCols = target.right - target.left + 1;
  const tiles = targetRows % height === 0 && targetCols % width === 0;
  const bottom = target.top + (tiles ? targetRows : height) - 1;
  const right = target.left + (tiles ? targetCols : width) - 1;
  const rect: Rect = {
    top: target.top,
    left: target.left,
    bottom: Math.min(bottom, MAX_ROWS - 1),
    right: Math.min(right, MAX_COLS - 1),
  };
  const cells: PastedCell[] = [];
  for (let row = rect.top; row <= rect.bottom; row++) {
    for (let col = rect.left; col <= rect.right; col++) {
      const r = (row - rect.top) % height;
      const c = (col - rect.left) % width;
      const typed = raw[r]?.[c] ?? "";
      if (!clip) {
        cells.push({ row, col, raw: typed });
        continue;
      }
      const moved =
        typed.startsWith("=") && !clip.cut
          ? shiftFormula(typed, row - (clip.from.row + r), col - (clip.from.col + c)).replaceAll("#REF!", "#¡REF!")
          : typed;
      cells.push({ row, col, raw: moved, format: clip.formats[r]?.[c] ?? "auto" });
    }
  }
  return { cells, rect, clipped: rect.bottom < bottom || rect.right < right };
}
