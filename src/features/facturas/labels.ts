import type { DocumentSummary } from "../../lib/api/types";
import { todayIso } from "../../lib/dates";
import { es } from "../../lib/i18n/es";
import type { IconName } from "../../lib/ui/Icon.svelte";

const f = es.facturas;

/** Name of a document for buttons and headings: "Factura 2026-001". */
export function documentName(doc: Pick<DocumentSummary, "kind" | "display_number">): string {
  const kind = f.kinds[doc.kind];
  return doc.display_number
    ? `${kind} ${doc.display_number}`
    : f.draftNumber.replace("{tipo}", kind);
}

/**
 * An issued invoice not paid after its due date. `today` is `YYYY-MM-DD`.
 * A rectified (corrected or cancelled) invoice is not chased.
 */
export function isOverdue(
  doc: Pick<DocumentSummary, "kind" | "status" | "payment_status" | "due_date"> & {
    rectified_by?: string | null;
  },
  today: string,
): boolean {
  return (
    doc.kind === "factura" &&
    doc.status === "emitida" &&
    doc.payment_status === "pendiente" &&
    !doc.rectified_by &&
    !!doc.due_date &&
    doc.due_date < today
  );
}

/** Look of the state (decoration: the words say it all). */
export function stateLook(
  doc: Parameters<typeof isOverdue>[0],
  today = todayIso(),
): { tone: "draft" | "late" | "wait" | "paid" | "done"; icon: IconName | null } {
  if (doc.status === "borrador") return { tone: "draft", icon: "edit" };
  if (isOverdue(doc, today)) return { tone: "late", icon: "warn" };
  if (doc.kind !== "factura") return { tone: "done", icon: null };
  return doc.payment_status === "pagada" ? { tone: "paid", icon: "ok" } : { tone: "wait", icon: "clock" };
}

/** State in words (never shown by colour alone). */
export function documentState(
  doc: Pick<DocumentSummary, "kind" | "status" | "payment_status" | "due_date" | "ready_to_issue" | "archived"> & {
    rectified_by?: string | null;
    invoiced?: boolean;
  },
  today = todayIso(),
): string {
  const parts: string[] = [];
  if (doc.status === "borrador") {
    parts.push(f.states.borrador);
    if (doc.ready_to_issue && (doc.kind === "factura" || doc.kind === "rectificativa")) parts.push(f.states.lista);
  } else if (doc.kind === "factura" || doc.kind === "rectificativa") {
    parts.push(f.states.emitida);
    if (doc.kind === "factura") {
      parts.push(doc.payment_status === "pagada" ? f.states.pagada : f.states.pendiente);
      if (isOverdue(doc, today)) parts.push(f.states.vencida);
    }
    if (doc.rectified_by) parts.push(f.states.rectificada.replace("{n}", doc.rectified_by));
  } else {
    parts.push(f.states.finalizado);
    if (doc.invoiced) parts.push(f.states.facturado);
  }
  if (doc.archived) parts.push(f.states.archivado);
  return parts.join(" · ");
}

/** The state in one or two words, for the short list of the home screen. */
export function shortState(doc: Parameters<typeof documentState>[0], today = todayIso()): string {
  if (doc.status === "borrador") return f.states.borrador;
  if (isOverdue(doc, today)) return f.states.vencida;
  if (doc.kind === "rectificativa") return f.states.emitida;
  if (doc.kind !== "factura") return doc.invoiced ? f.states.facturado : f.states.finalizado;
  return doc.payment_status === "pagada" ? f.states.pagada : f.states.pendienteShort;
}
