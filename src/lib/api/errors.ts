import { es } from "../i18n/es";

/** Error as the Rust command layer sends it (src-tauri/src/commands.rs). */
export interface ApiErrorData {
  code: string;
  field?: string;
  reason?: string;
  holder?: string;
}

export class ApiError extends Error {
  readonly code: string;
  readonly field?: string;
  readonly reason?: string;
  readonly holder?: string;

  constructor(data: ApiErrorData) {
    super(data.code);
    this.name = "ApiError";
    this.code = data.code;
    this.field = data.field;
    this.reason = data.reason;
    this.holder = data.holder;
  }
}

function isErrorData(value: unknown): value is ApiErrorData {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { code?: unknown }).code === "string"
  );
}

export function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;
  if (isErrorData(error)) return new ApiError(error);
  return new ApiError({ code: "unknown" });
}

type Table = Readonly<Record<string, string>>;
const codes: Table = es.errors.codes;
const reasons: Table = es.errors.reasons;
const specific: Table = es.errors.specific;
const fields: Table = es.errors.fields;

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Plain-language Spanish message for a field problem (also used for issue checks). */
export function fieldMessage(field: string, reason: string): string {
  const exact = specific[`${field}.${reason}`];
  if (exact) return exact;
  const template = reasons[reason];
  const name = fields[field] ?? "este dato";
  if (!template) return capitalize(`revisa ${name}.`);
  return capitalize(template.replace("{campo}", name));
}

/** Plain-language Spanish message for any error thrown by the API. */
export function errorMessage(error: unknown): string {
  const e = toApiError(error);
  if (e.code === "invalid" && e.field && e.reason) return fieldMessage(e.field, e.reason);
  return codes[e.code] ?? codes.unknown ?? "";
}
