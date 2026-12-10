/**
 * Validation of Spanish tax identifiers (NIF: DNI, NIE, CIF) and IBANs for
 * inline form errors. Mirror of crates/core/src/validate.rs; both run
 * tests/fixtures/validate.json. These checks catch typing mistakes; they do
 * not prove that an identifier exists.
 */

export type TaxIdKind = "dni" | "nie" | "cif";
export type ValidationError = "empty" | "format" | "length" | "check";

export type Result<T> = { ok: true; value: T } | { ok: false; error: ValidationError };

export interface TaxId {
  kind: TaxIdKind;
  /** Upper case, without spaces, dots or hyphens. */
  normalized: string;
}

const DNI_LETTERS = "TRWAGMYFPDXBNJZSQVHLCKE";
const CIF_CONTROL_LETTERS = "JABCDEFGHI";
const CIF_LETTER_ONLY = "KLMNPQRSW";
const CIF_DIGIT_ONLY = "ABEH";

const fail = (error: ValidationError): { ok: false; error: ValidationError } => ({
  ok: false,
  error,
});

/** Control value (0–9) of the seven digits of a CIF or a K/L/M identifier. */
function cifControl(digits: string): number {
  let sum = 0;
  for (let index = 0; index < digits.length; index++) {
    const value = digits.charCodeAt(index) - 48;
    if (index % 2 === 0) {
      const doubled = value * 2;
      sum += Math.floor(doubled / 10) + (doubled % 10);
    } else {
      sum += value;
    }
  }
  return (10 - (sum % 10)) % 10;
}

/** Validates a Spanish NIF (DNI, NIE or CIF) and returns its normalized form. */
export function validateTaxId(input: string): Result<TaxId> {
  const normalized = input.replace(/[\s.-]/g, "").toUpperCase();
  if (normalized === "") return fail("empty");
  const match = /^([0-9A-Z])(\d{7})([0-9A-Z])$/.exec(normalized);
  if (!match) return fail("format");
  const [, first, middle, last] = match as unknown as [string, string, string, string];

  if (/[0-9XYZ]/.test(first)) {
    const lead = first === "X" ? "0" : first === "Y" ? "1" : first === "Z" ? "2" : first;
    const expected = DNI_LETTERS[Number(lead + middle) % 23];
    if (last !== expected) return fail(/[A-Z]/.test(last) ? "check" : "format");
    return { ok: true, value: { kind: /[XYZ]/.test(first) ? "nie" : "dni", normalized } };
  }

  if (/[A-HJNP-SUVWKLM]/.test(first)) {
    const control = cifControl(middle);
    const digitOk = last === String(control);
    const letterOk = last === CIF_CONTROL_LETTERS[control];
    const ok = CIF_LETTER_ONLY.includes(first)
      ? letterOk
      : CIF_DIGIT_ONLY.includes(first)
        ? digitOk
        : digitOk || letterOk;
    if (!ok) return fail("check");
    return { ok: true, value: { kind: "KLM".includes(first) ? "dni" : "cif", normalized } };
  }

  return fail("format");
}

/** IBAN length per country; other countries use the generic 15–34 range. */
const IBAN_LENGTHS: Record<string, number> = {
  ES: 24, AD: 24, RO: 24, PT: 25, FR: 27, IT: 27, DE: 22, GB: 22, IE: 22,
  NL: 18, BE: 16, LU: 20, AT: 20, CH: 21, PL: 28, MA: 28,
};

/** Validates an IBAN (ISO 13616, mod 97) and returns it without spaces, in upper case. */
export function validateIban(input: string): Result<string> {
  const normalized = input.replace(/\s/g, "").toUpperCase();
  if (normalized === "") return fail("empty");
  if (!/^[A-Z]{2}\d{2}[0-9A-Z]+$/.test(normalized)) return fail("format");
  const expected = IBAN_LENGTHS[normalized.slice(0, 2)];
  const lengthOk =
    expected === undefined
      ? normalized.length >= 15 && normalized.length <= 34
      : normalized.length === expected;
  if (!lengthOk) return fail("length");
  // Move the first four characters to the end, map A=10 … Z=35, then mod 97.
  let remainder = 0;
  for (const char of normalized.slice(4) + normalized.slice(0, 4)) {
    const code = char.charCodeAt(0);
    remainder =
      code <= 57 ? (remainder * 10 + (code - 48)) % 97 : (remainder * 100 + (code - 55)) % 97;
  }
  if (remainder !== 1) return fail("check");
  return { ok: true, value: normalized };
}

/** Groups a normalized IBAN in blocks of four for display. */
export function formatIban(normalized: string): string {
  return normalized.replace(/(.{4})(?=.)/g, "$1 ");
}
