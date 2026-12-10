/** The `.ohoja` file: plain JSON with what the user typed and the formats (never the results). */
import { cellName, parseCellName } from "./address";
import { FORMAT_IDS, type FormatId } from "./format";

export const ROWS = 100;
export const COLS = 26;
export const FILE_VERSION = 1;
export const FILE_EXTENSION = "ohoja";

export interface SheetData {
  /** Typed content by address ("B3"); empty cells are absent. */
  cells: Map<string, string>;
  formats: Map<string, FormatId>;
}

export type SheetFileProblem = "invalid" | "too_new";

export class SheetFileError extends Error {
  readonly problem: SheetFileProblem;
  constructor(problem: SheetFileProblem) {
    super(problem);
    this.name = "SheetFileError";
    this.problem = problem;
  }
}

export const key = (row: number, col: number): string => cellName(row, col);

export function serializeSheet(data: SheetData): string {
  const sorted = <T>(map: Map<string, T>): Record<string, T> =>
    Object.fromEntries(
      [...map.entries()].sort(([a], [b]) => {
        const pa = parseCellName(a)!;
        const pb = parseCellName(b)!;
        return pa.row - pb.row || pa.col - pb.col;
      }),
    );
  return JSON.stringify(
    {
      app: "opendocx",
      kind: "hoja",
      version: FILE_VERSION,
      cells: sorted(data.cells),
      formats: sorted(data.formats),
    },
    null,
    2,
  );
}

function inGrid(address: string): boolean {
  const cell = parseCellName(address);
  return cell !== null && cell.row < ROWS && cell.col < COLS;
}

export function parseSheet(text: string): SheetData {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new SheetFileError("invalid");
  }
  if (typeof raw !== "object" || raw === null) throw new SheetFileError("invalid");
  const file = raw as Record<string, unknown>;
  if (file.app !== "opendocx" || file.kind !== "hoja" || typeof file.version !== "number") {
    throw new SheetFileError("invalid");
  }
  if (file.version > FILE_VERSION) throw new SheetFileError("too_new");

  const cells = new Map<string, string>();
  const formats = new Map<string, FormatId>();
  const rawCells = file.cells ?? {};
  const rawFormats = file.formats ?? {};
  if (typeof rawCells !== "object" || rawCells === null) throw new SheetFileError("invalid");
  if (typeof rawFormats !== "object" || rawFormats === null) throw new SheetFileError("invalid");
  for (const [address, value] of Object.entries(rawCells)) {
    if (!inGrid(address) || typeof value !== "string") throw new SheetFileError("invalid");
    if (value !== "") cells.set(address, value);
  }
  for (const [address, value] of Object.entries(rawFormats)) {
    if (!inGrid(address) || !FORMAT_IDS.includes(value as FormatId)) {
      throw new SheetFileError("invalid");
    }
    if (value !== "auto") formats.set(address, value as FormatId);
  }
  return { cells, formats };
}
