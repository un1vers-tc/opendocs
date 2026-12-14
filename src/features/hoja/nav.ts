/** Where a key moves the active cell of the grid (ARIA grid pattern). */
import type { Cell } from "./address";

/** Rows jumped by Re Pág / Av Pág. */
export const PAGE_ROWS = 10;

/**
 * The cell `key` moves to from `at` in a grid of `rows` × `cols`, or null if
 * the key does not move. Ctrl+arrow goes to the edge, Home/End to the start
 * or end of the row (with Ctrl, of the sheet), PageUp/PageDown 10 rows.
 */
export function moveTo(key: string, ctrl: boolean, at: Cell, rows: number, cols: number): Cell | null {
  const clamp = (row: number, col: number): Cell => ({
    row: Math.min(Math.max(row, 0), rows - 1),
    col: Math.min(Math.max(col, 0), cols - 1),
  });
  switch (key) {
    case "ArrowUp":
      return clamp(ctrl ? 0 : at.row - 1, at.col);
    case "ArrowDown":
      return clamp(ctrl ? rows - 1 : at.row + 1, at.col);
    case "ArrowLeft":
      return clamp(at.row, ctrl ? 0 : at.col - 1);
    case "ArrowRight":
      return clamp(at.row, ctrl ? cols - 1 : at.col + 1);
    case "Home":
      return clamp(ctrl ? 0 : at.row, 0);
    case "End":
      return clamp(ctrl ? rows - 1 : at.row, cols - 1);
    case "PageUp":
      return clamp(at.row - PAGE_ROWS, at.col);
    case "PageDown":
      return clamp(at.row + PAGE_ROWS, at.col);
    default:
      return null;
  }
}
