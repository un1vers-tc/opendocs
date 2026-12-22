/**
 * Mirror of the Rust model (crates/core/src/model.rs). Field names stay in
 * snake_case, as serde sends them. Money in cents, quantities in thousandths,
 * rates in basis points (2100 = 21 %), dates as `YYYY-MM-DD`.
 */

export type DocKind = "factura" | "rectificativa" | "presupuesto" | "albaran";
export type DocStatus = "borrador" | "emitida";
export type IvaMode = "general" | "reducido" | "isp";
export type Unit = "m2" | "ml" | "h" | "ud";
export type PaymentStatus = "pendiente" | "pagada";

export interface Issuer {
  legal_name: string;
  nif: string;
  address: string;
  postal_code: string;
  city: string;
  province: string;
  phone: string;
  email: string;
  iban: string;
  logo_blob: string | null;
}

export interface TaxSettings {
  iva_general_bp: number;
  iva_reducido_bp: number;
  irpf_options_bp: number[];
  irpf_default_bp: number;
  isp_legend: string;
  reducido_note: string;
}

/** Where an invoice series stands in a year (Ajustes → Numeración). */
export interface SeriesStart {
  kind: "factura" | "rectificativa";
  year: number;
  /** Visible number of the next document, e.g. "2026-046". */
  next: string;
  /** True while nothing has been issued in that series this year. */
  can_set: boolean;
}

export interface InvoiceSettings {
  payment_terms_days: number | null;
  footer_note: string;
}

export type DocFont = "sans" | "serif";
export type LogoPosition = "left" | "right" | "center";

/** Look of the PDF and .docx documents (Ajustes, synced). */
export interface DocumentStyle {
  /** `#rrggbb` */
  accent: string;
  font: DocFont;
  logo_position: LogoPosition;
}

export const DEFAULT_STYLE: DocumentStyle = { accent: "#6d28d9", font: "sans", logo_position: "left" };

export interface ClientInput {
  name: string;
  nif: string;
  address: string;
  postal_code: string;
  city: string;
  province: string;
  country: string;
  email: string;
  phone: string;
  notes: string;
}

export interface ErasureReport {
  documents_cleared: number;
  invoices_kept: number;
}

export interface Client extends ClientInput {
  id: string;
  erased_at: number | null;
}

export interface ClientSnapshot {
  name: string;
  nif: string;
  address: string;
  postal_code: string;
  city: string;
  province: string;
  country: string;
}

export interface CatalogueInput {
  description: string;
  unit: Unit;
  unit_price_cents: number;
  active: boolean;
}

export interface CatalogueItem extends CatalogueInput {
  id: string;
}

export interface LineInput {
  catalogue_item_id: string | null;
  description: string;
  quantity_milli: number;
  unit: Unit;
  unit_price_cents: number;
}

export interface Line extends LineInput {
  position: number;
  amount_cents: number;
}

export interface DocumentInput {
  client_id: string | null;
  issue_date: string | null;
  operation_date: string | null;
  due_date: string | null;
  iva_mode: IvaMode;
  irpf_bp: number;
  lines: LineInput[];
  notes: string;
  rectification_reason: string | null;
  ready_to_issue: boolean;
}

export interface Document {
  id: string;
  kind: DocKind;
  status: DocStatus;
  series_code: string | null;
  year: number | null;
  number: number | null;
  display_number: string | null;
  issue_date: string | null;
  operation_date: string | null;
  due_date: string | null;
  client_id: string | null;
  client: ClientSnapshot | null;
  issuer: Issuer | null;
  iva_mode: IvaMode;
  iva_bp: number;
  irpf_bp: number;
  lines: Line[];
  base_cents: number;
  iva_cents: number;
  irpf_cents: number;
  total_cents: number;
  legal_text: string;
  notes: string;
  payment_status: PaymentStatus;
  paid_at: string | null;
  rectifies_id: string | null;
  rectification_reason: string | null;
  source_id: string | null;
  template_id: string | null;
  ready_to_issue: boolean;
  archived: boolean;
  issued_at: number | null;
  issued_by_device: string | null;
  content_hash: string | null;
  /** Footer frozen when the document was issued; null before. */
  footer_text?: string | null;
  /** Number of the issued rectificativa of this document (read-only). */
  rectified_by?: string | null;
  /** Invoice made from this quote or delivery note (read-only). */
  invoiced_in?: { id: string; display_number: string | null } | null;
}

export interface DocumentSummary {
  id: string;
  kind: DocKind;
  status: DocStatus;
  display_number: string | null;
  issue_date: string | null;
  due_date: string | null;
  client_name: string;
  total_cents: number;
  payment_status: PaymentStatus;
  archived: boolean;
  ready_to_issue: boolean;
  rectified_by: string | null;
  /** An invoice (even a draft) was already made from this quote or delivery note. */
  invoiced?: boolean;
}

export interface DocumentFilter {
  kind?: DocKind | null;
  status?: DocStatus | null;
  payment?: PaymentStatus | null;
  include_archived?: boolean;
}

/** Something that stops a document from being issued. */
export interface Problem {
  field: string;
  code: string;
}

export interface SetupStatus {
  installed: boolean;
  has_issuer: boolean;
  holds_numbering: boolean;
  device_id: string;
}
