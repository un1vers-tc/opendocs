/** Typed wrappers of the "Facturas y albaranes" commands (src-tauri/src/commands.rs). */
import { call } from "./client";
import type {
  CatalogueInput,
  CatalogueItem,
  Client,
  ClientInput,
  DocKind,
  Document,
  DocumentFilter,
  DocumentInput,
  DocumentSummary,
  DocumentStyle,
  ErasureReport,
  InvoiceSettings,
  Issuer,
  PaymentStatus,
  SeriesStart,
  Problem,
  SetupStatus,
  TaxSettings,
} from "./types";

export const setupStatus = () => call<SetupStatus>("setup_status");
export const completeSetup = (issuer: Issuer, irpfDefaultBp: number, deviceName: string) =>
  call<Issuer>("complete_setup", { issuer, irpfDefaultBp, deviceName });

export const getIssuer = () => call<Issuer | null>("get_issuer");
export const saveIssuer = (issuer: Issuer) => call<Issuer>("save_issuer", { issuer });
export const getTaxSettings = () => call<TaxSettings>("get_tax_settings");
export const saveTaxSettings = (tax: TaxSettings) => call<TaxSettings>("save_tax_settings", { tax });
export const seriesStarts = (year: number) => call<SeriesStart[]>("series_starts", { year });
export const setSeriesStart = (kind: SeriesStart["kind"], lastNumber: number, lastIssueDate: string) =>
  call<SeriesStart>("set_series_start", { kind, lastNumber, lastIssueDate });
export const getInvoiceSettings = () => call<InvoiceSettings>("get_invoice_settings");
export const saveInvoiceSettings = (invoice: InvoiceSettings) =>
  call<InvoiceSettings>("save_invoice_settings", { invoice });

export const listClients = () => call<Client[]>("list_clients");
export const saveClient = (id: string | null, input: ClientInput) =>
  call<Client>("save_client", { id, input });
/** Deletes the client and erases their data (GDPR); issued invoices keep their copy. */
export const deleteClient = (id: string) => call<ErasureReport>("delete_client", { id });

export const listCatalogue = () => call<CatalogueItem[]>("list_catalogue");
export const saveCatalogueItem = (id: string | null, input: CatalogueInput) =>
  call<CatalogueItem>("save_catalogue_item", { id, input });
export const deleteCatalogueItem = (id: string) => call<void>("delete_catalogue_item", { id });

export const listDocuments = (filter: DocumentFilter = {}) =>
  call<DocumentSummary[]>("list_documents", { filter });
export const getDocument = (id: string) => call<Document>("get_document", { id });
export const createDocument = (kind: DocKind) => call<Document>("create_document", { kind });
export const saveDocument = (id: string, input: DocumentInput) =>
  call<Document>("save_document", { id, input });
export const deleteDocument = (id: string) => call<void>("delete_document", { id });
export const issueProblems = (id: string) => call<Problem[]>("issue_problems", { id });
export const previewNumber = (id: string) => call<string | null>("preview_number", { id });
export const issueDocument = (id: string) => call<Document>("issue_document", { id });
export const setPayment = (id: string, status: PaymentStatus, paidAt: string | null) =>
  call<Document>("set_payment", { id, status, paidAt });
export const setArchived = (id: string, archived: boolean) =>
  call<Document>("set_archived", { id, archived });
export const duplicateDocument = (id: string, asKind: DocKind | null = null) =>
  call<Document>("duplicate_document", { id, asKind });
export const rectifyDocument = (id: string, reason: string) =>
  call<Document>("rectify_document", { id, reason });

/** Saves the document as PDF in the output folder; returns the file path. */
export const getStyle = () => call<DocumentStyle>("get_style");
export const saveStyle = (style: DocumentStyle) => call<DocumentStyle>("save_style", { style });
/** `withTemplate`: opendocx's layout in the colour and font of the user's Word template. */
export const exportPdf = (id: string, withTemplate = false) => call<string>("export_pdf", { id, withTemplate });
/** Saves the document as an Excel file with its formulas. */
export const exportXlsx = (id: string) => call<string>("export_xlsx", { id });
/** Saves a .docx built in the UI; bytes travel as a plain number array. */
export const exportDocx = (id: string, bytes: Uint8Array, withTemplate = false) =>
  call<string>("export_docx", { id, bytes: Array.from(bytes), withTemplate });
