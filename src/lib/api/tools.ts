/** Everyday helpers whose rules are in Rust (src-tauri/src/tools.rs). */
import { call } from "./client";
import type { DocKind, Document } from "./types";

export interface MoneySummary {
  pending_cents: number;
  pending_count: number;
  overdue_cents: number;
  overdue_count: number;
  year: number;
  quarter: number;
  quarter_base_cents: number;
  quarter_iva_cents: number;
  quarter_count: number;
}
export const moneySummary = () => call<MoneySummary>("money_summary");

export interface PendingNote {
  id: string;
  display_number: string;
  issue_date: string;
  total_cents: number;
}
export interface ClientNotes {
  client_id: string;
  client_name: string;
  notes: PendingNote[];
}
/** Finished delivery notes that no invoice includes yet, by client. */
export const pendingNotes = () => call<ClientNotes[]>("pending_notes");
/** One draft invoice with every line of these delivery notes. */
export const invoiceNotes = (ids: string[]) => call<Document>("invoice_notes", { ids });

export type Purpose = "send" | "reminder";
export interface Message {
  subject: string;
  body: string;
  email: string;
  phone: string;
}
export const documentMessage = (id: string, purpose: Purpose) =>
  call<Message>("document_message", { id, purpose });
/** Opens the e-mail program or WhatsApp with the text; the user sends it there. */
export const openMessage = (channel: "email" | "whatsapp", to: string, subject: string, body: string) =>
  call<void>("open_message", { channel, to, subject, body });

/** A cell of a list: what it shows, and its number if it is one. */
export interface ListCell {
  text: string;
  number: number | null;
}
/** A draft with the lines of a list of the spreadsheet. */
export const documentFromList = (kind: DocKind, rows: ListCell[][]) =>
  call<{ document: Document; without_price: number }>("document_from_list", { kind, rows });

/** What was typed in a sheet and its formats, by address. */
export interface SheetContent {
  cells: Record<string, string>;
  formats: Record<string, string>;
}
/** The cells an action changes, and where to go afterwards. */
export interface SheetEdit {
  changes: { row: number; col: number; raw: string; format: string }[];
  row: number;
  col: number;
}
export const sheetAddLine = (sheet: SheetContent, row: number) =>
  call<SheetEdit>("sheet_add_line", { sheet, row });
export const sheetRemoveLine = (sheet: SheetContent, row: number, col: number) =>
  call<SheetEdit>("sheet_remove_line", { sheet, row, col });
export const sheetAddUp = (
  sheet: SheetContent,
  block: { top: number; left: number; bottom: number; right: number },
) => call<SheetEdit>("sheet_add_up", { sheet, ...block });
