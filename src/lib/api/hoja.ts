/** Spreadsheet files (.ohoja, src-tauri/src/sheets.rs). */
import { call } from "./client";

export interface OpenedSheet {
  name: string;
  content: string;
}

/** Null when the user closes the dialog. */
export const openSheet = () => call<OpenedSheet | null>("open_sheet");
/** Returns the saved path, or null when the user closes the dialog. */
export const saveSheet = (content: string, suggestedName: string) =>
  call<string | null>("save_sheet", { content, suggestedName });
