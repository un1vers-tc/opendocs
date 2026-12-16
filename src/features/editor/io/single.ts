/**
 * One export at a time, in the editor and the spreadsheet: a second click
 * while a slow one (a long PDF) is still running only says to wait.
 */
import { es } from "../../../lib/i18n/es";
import { announce } from "../../../lib/ui/toast.svelte";

let exporting = false;

/** True while an export is being built or saved. */
export const isExporting = (): boolean => exporting;

/** Runs one export at a time; null (and «wait») if another is running. */
export async function single(working: string, run: () => Promise<string | null>): Promise<string | null> {
  if (exporting) {
    announce(es.editor.exportBusy);
    return null;
  }
  exporting = true;
  announce(working);
  try {
    return await run();
  } finally {
    exporting = false;
  }
}
