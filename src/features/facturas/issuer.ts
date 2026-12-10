/** The contractor's own details: shared by the first-run wizard and Ajustes. */
import { fieldMessage } from "../../lib/api/errors";
import type { Issuer } from "../../lib/api/types";
import { validateIban, validateTaxId } from "../../lib/validate";

/** Form order of the issuer fields: the first one with an error gets the focus. */
export const ISSUER_ORDER = [
  "legal_name",
  "nif",
  "address",
  "postal_code",
  "city",
  "email",
  "iban",
] as const;

export function emptyIssuer(): Issuer {
  return {
    legal_name: "",
    nif: "",
    address: "",
    postal_code: "",
    city: "",
    province: "",
    phone: "",
    email: "",
    iban: "",
    logo_blob: null,
  };
}

/** Checks what RD 1619/2012 art. 6 requires of the issuer, plus the IBAN if given. */
export function checkIssuer(issuer: Issuer): Record<string, string> {
  const found: Record<string, string> = {};
  for (const field of ["legal_name", "address", "postal_code", "city"] as const) {
    if (!issuer[field].trim()) found[field] = fieldMessage(field, "required");
  }
  const nif = validateTaxId(issuer.nif);
  if (!nif.ok) found.nif = fieldMessage("nif", nif.error === "empty" ? "required" : nif.error);
  if (issuer.iban.trim()) {
    const iban = validateIban(issuer.iban);
    if (!iban.ok) found.iban = fieldMessage("iban", iban.error);
  }
  return found;
}
