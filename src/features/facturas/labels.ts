import type { DocumentSummary } from "../../lib/api/types";
import { es } from "../../lib/i18n/es";

const f = es.facturas;

/** Name of a document for buttons and headings: "Factura 2026-001". */
export function documentName(doc: Pick<DocumentSummary, "kind" | "display_number">): string {
  const kind = f.kinds[doc.kind];
  return doc.display_number
    ? `${kind} ${doc.display_number}`
    : f.draftNumber.replace("{tipo}", kind);
}

/** State in words (never shown by colour alone). */
export function documentState(doc: DocumentSummary): string {
  const parts: string[] = [];
  if (doc.status === "borrador") {
    parts.push(f.states.borrador);
  } else if (doc.kind === "factura" || doc.kind === "rectificativa") {
    parts.push(f.states.emitida);
    if (doc.kind === "factura") {
      parts.push(doc.payment_status === "pagada" ? f.states.pagada : f.states.pendiente);
    }
    if (doc.rectified_by) parts.push(f.states.rectificada.replace("{n}", doc.rectified_by));
  } else {
    parts.push(f.states.finalizado);
  }
  if (doc.archived) parts.push(f.states.archivado);
  return parts.join(" · ");
}
