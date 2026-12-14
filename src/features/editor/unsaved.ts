/**
 * A document or spreadsheet whose last changes could not be saved when its
 * screen had to close without asking (another tab chosen, the app locked).
 * It stays in memory only, and the «Word y Excel» tab opens it again when it
 * is shown (REVIEW-phase4 H1).
 */
import type { OhojaSheet } from "../hoja/ohoja";
import type { OdocDocument } from "./odoc";

export type Unsaved =
  | { kind: "doc"; doc: OdocDocument; path: string | null }
  | { kind: "sheet"; doc: OhojaSheet; path: string | null };

let kept: Unsaved | null = null;
/** Id of the document just reopened, so its screen knows it is not saved yet. */
let reopened: string | null = null;

export function keepUnsaved(entry: Unsaved): void {
  kept = entry;
}

/** The kept document, once (null if there is none). */
export function takeUnsaved(): Unsaved | null {
  const entry = kept;
  kept = null;
  reopened = entry?.doc.id ?? null;
  return entry;
}

/** True once for the document `takeUnsaved` returned: its changes still have to be saved. */
export function wasReopenedUnsaved(id: string): boolean {
  if (reopened !== id) return false;
  reopened = null;
  return true;
}
