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
