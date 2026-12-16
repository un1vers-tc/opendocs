/**
 * CSV files: text, one row per line, cells separated by `;` (the usual one
 * in Spain, because the comma is the decimal mark) or `,`, with quotes
 * around cells that contain the separator, quotes or line breaks.
 */

export type CsvSeparator = ";" | ",";

export interface CsvOptions {
  separator: CsvSeparator;
  /** UTF-8 «BOM» at the start, so Excel reads the accents right. */
  bom: boolean;
}

export const CSV_DEFAULTS: CsvOptions = { separator: ";", bom: true };

/** UTF-8 (with or without BOM); old Windows files fall back to windows-1252. */
export function decodeCsv(bytes: Uint8Array): string {
  let text: string;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    text = new TextDecoder("windows-1252").decode(bytes);
  }
  return text.replace(/^﻿/, "");
}

/** The separator used in the first lines: `;`, `,` or tab (the most frequent outside quotes; `;` on a tie). */
export function detectSeparator(text: string): string {
  const counts = new Map<string, number>([
    [";", 0],
    [",", 0],
    ["\t", 0],
  ]);
  let quoted = false;
  let lines = 0;
  for (const ch of text.slice(0, 64 * 1024)) {
    if (ch === '"') quoted = !quoted;
    else if (!quoted && ch === "\n" && ++lines >= 5) break;
    else if (!quoted && counts.has(ch)) counts.set(ch, counts.get(ch)! + 1);
  }
  let best = ";";
  for (const [separator, count] of counts) if (count > counts.get(best)!) best = separator;
  return best;
}

/** Rows of cells (RFC 4180: `""` is a quote inside quotes; CRLF, LF or CR end a row). */
export function parseCsv(text: string, separator = detectSeparator(text)): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  let i = 0;
  const endRow = () => {
    row.push(cell);
    rows.push(row);
    row = [];
    cell = "";
  };
  while (i < text.length) {
    const ch = text[i]!;
    if (quoted) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          cell += '"';
          i++;
        } else quoted = false;
      } else cell += ch;
    } else if (ch === '"' && cell === "") {
      quoted = true;
    } else if (ch === separator) {
      row.push(cell);
      cell = "";
    } else if (ch === "\r" || ch === "\n") {
      if (ch === "\r" && text[i + 1] === "\n") i++;
      endRow();
    } else cell += ch;
    i++;
  }
  if (cell !== "" || row.length > 0) endRow();
  return rows;
}

function quote(cell: string, separator: string): string {
  return cell.includes(separator) || /["\r\n]/.test(cell) || cell !== cell.trim() ? `"${cell.replace(/"/g, '""')}"` : cell;
}

/** The CSV text of the rows (CRLF between rows, as Excel writes it). */
export function buildCsv(rows: readonly (readonly string[])[], separator: CsvSeparator): string {
  return rows.map((row) => row.map((cell) => quote(cell, separator)).join(separator)).join("\r\n") + "\r\n";
}

/** The file's bytes: UTF-8, with the BOM first if asked. */
export function csvBytes(text: string, bom: boolean): Uint8Array {
  return new TextEncoder().encode(bom ? `﻿${text}` : text);
}
