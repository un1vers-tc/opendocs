/**
 * What a document needs a Word template to show (RD 1619/2012, art. 6), so
 * «Guardar con mi plantilla» never makes an invoice without mandatory data.
 * Light on purpose: no docxtemplater here, so the document view can use it.
 */
import type { Document } from "../api/types";

/** `{ Número }` → `numero`; `{cliente nombre}` → `cliente_nombre`. */
export function normalizeTag(tag: string): string {
  return tag
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .trim()
    .toLowerCase()
    .replace(/[\s-]+/g, "_");
}

const LOOP = "lineas";
const FISCAL_TAGS = [
  "numero",
  "fecha",
  "emisor_nombre",
  "emisor_nif",
  "emisor_direccion",
  "emisor_poblacion",
  "cliente_nombre",
  "cliente_nif",
  "cliente_direccion",
  "cliente_poblacion",
  LOOP,
  "base",
  "iva_porcentaje",
  "iva",
  "total",
];
const FISCAL_LINE_TAGS = ["descripcion", "cantidad", "precio", "importe"];

/**
 * Tags `doc` needs that a template with these tag paths (`lineas.cantidad`…)
 * does not have. Invoices need every mandatory datum that applies to them;
 * every other kind needs `{tipo}`, so a quote is never titled «Factura».
 */
export function missingFor(doc: Document, tags: readonly string[]): string[] {
  const seen = new Set<string>();
  const inLines = new Set<string>();
  for (const path of tags) {
    const parts = path.split(".").map(normalizeTag).filter(Boolean);
    const loop = parts.indexOf(LOOP);
    parts.forEach((part, i) => (loop >= 0 && i > loop ? inLines : seen).add(part));
  }
  const need = doc.kind === "factura" ? [] : ["tipo"];
  const fiscal = doc.kind === "factura" || doc.kind === "rectificativa";
  if (fiscal) {
    need.push(...FISCAL_TAGS);
    if (doc.irpf_bp > 0) need.push("irpf");
    if (doc.operation_date && doc.operation_date !== doc.issue_date) need.push("fecha_operacion");
    if (doc.legal_text.trim()) need.push("texto_legal");
  }
  const missing = need.filter((tag) => !seen.has(tag));
  if (fiscal) missing.push(...FISCAL_LINE_TAGS.filter((tag) => !inLines.has(tag)));
  return missing;
}

/** Mirror of `REQUIRED_TAGS` in crates/core/src/templates.rs (a Vitest compares them). */
export const REQUIRED_TAGS = [
  "tipo",
  "numero",
  "fecha",
  "fecha_operacion",
  "emisor_nombre",
  "emisor_nif",
  "emisor_direccion",
  "emisor_poblacion",
  "cliente_nombre",
  "cliente_nif",
  "cliente_direccion",
  "cliente_poblacion",
  LOOP,
  "base",
  "iva_porcentaje",
  "iva",
  "irpf",
  "total",
  "texto_legal",
];
/** Mirror of `REQUIRED_LINE_TAGS` in crates/core/src/templates.rs. */
export const REQUIRED_LINE_TAGS = FISCAL_LINE_TAGS;

/**
 * Required data a template with these tag paths does not show, the way the
 * core's `check_tags` reports it after import (used while mapping a template).
 */
export function templateMissing(tags: readonly string[]): string[] {
  const seen = new Set<string>();
  const inLines = new Set<string>();
  for (const path of tags) {
    const parts = path.split(".").map(normalizeTag).filter(Boolean);
    const loop = parts.indexOf(LOOP);
    parts.forEach((part, i) => (loop >= 0 && i > loop ? inLines : seen).add(part));
  }
  return [
    ...REQUIRED_TAGS.filter((tag) => !seen.has(tag)),
    ...REQUIRED_LINE_TAGS.filter((tag) => !inLines.has(tag)),
  ];
}
