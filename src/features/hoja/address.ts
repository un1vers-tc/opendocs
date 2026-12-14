/** Cell addresses in the usual spreadsheet style: column letters + row number ("B3"). */

/** 0 → "A", 25 → "Z", 26 → "AA". */
export function columnName(col: number): string {
  let name = "";
  let n = col;
  do {
    name = String.fromCharCode(65 + (n % 26)) + name;
    n = Math.floor(n / 26) - 1;
  } while (n >= 0);
  return name;
}

export function cellName(row: number, col: number): string {
  return `${columnName(col)}${row + 1}`;
}

/** "B3" → { row: 2, col: 1 }; null when it is not an address. */
export function parseCellName(name: string): { row: number; col: number } | null {
  const match = /^([A-Z]+)([1-9]\d*)$/.exec(name.toUpperCase());
  if (!match) return null;
  let col = 0;
  for (const letter of match[1]!) col = col * 26 + (letter.charCodeAt(0) - 64);
  return { row: Number(match[2]) - 1, col: col - 1 };
}

export interface Cell {
  row: number;
  col: number;
}

/** A block of cells, corners included (top ≤ bottom, left ≤ right). */
export interface Rect {
  top: number;
  left: number;
  bottom: number;
  right: number;
}

/** The block between two corners, in any order. */
export function rectOf(a: Cell, b: Cell): Rect {
  return {
    top: Math.min(a.row, b.row),
    left: Math.min(a.col, b.col),
    bottom: Math.max(a.row, b.row),
    right: Math.max(a.col, b.col),
  };
}

export function inRect(rect: Rect, row: number, col: number): boolean {
  return row >= rect.top && row <= rect.bottom && col >= rect.left && col <= rect.right;
}

export function rectSize(rect: Rect): number {
  return (rect.bottom - rect.top + 1) * (rect.right - rect.left + 1);
}

/** "B3" for one cell, "B3:C5" for a block. */
export function rectName(rect: Rect): string {
  const first = cellName(rect.top, rect.left);
  return rectSize(rect) === 1 ? first : `${first}:${cellName(rect.bottom, rect.right)}`;
}

/** "b3" or "B3:C5" (also "C5:B3") → the block; null when it is neither. */
export function parseRect(text: string): Rect | null {
  const [first, second, extra] = text.replace(/\s/g, "").split(":");
  if (extra !== undefined || !first) return null;
  const a = parseCellName(first);
  const b = second === undefined ? a : parseCellName(second);
  return a && b ? rectOf(a, b) : null;
}
