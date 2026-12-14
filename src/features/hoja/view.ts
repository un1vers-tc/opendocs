/** What a cell shows: its result, formatted, and how it is aligned. */
import type { CellResult } from "./engine";
import { formatNumber, type FormatId } from "./format";

export interface CellView {
  text: string;
  /** Numbers to the right, text to the left, true/false and errors centred. */
  align: "left" | "right" | "center";
  /** Set when the formula failed: the code shown and the engine's error type. */
  error: { code: string; type: string } | null;
}

export const EMPTY_VIEW: CellView = { text: "", align: "left", error: null };

export function cellView(result: CellResult, format: FormatId): CellView {
  switch (result.kind) {
    case "number":
      return {
        text: formatNumber(result.value, format === "auto" ? result.hint : format),
        align: "right",
        error: null,
      };
    case "text":
      return { text: result.value, align: "left", error: null };
    case "boolean":
      return { text: result.value ? "VERDADERO" : "FALSO", align: "center", error: null };
    case "error":
      return { text: result.code, align: "center", error: { code: result.code, type: result.type } };
    default:
      return EMPTY_VIEW;
  }
}
