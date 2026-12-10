/**
 * Money rules for the live preview. Mirror of crates/core/src/money.rs; both
 * run tests/fixtures/money.json. The Rust side is the authority when a
 * document is saved or issued.
 *
 * - amounts: integer cents
 * - quantities: integer thousandths of a unit (3 decimals)
 * - rates: basis points (2100 = 21 %)
 * - rounding: half away from zero, symmetric for negative amounts
 */

/** Largest amount accepted (2^53 − 1): every value stays an exact integer. */
export const MAX_AMOUNT = Number.MAX_SAFE_INTEGER;

/** Highest valid rate: 100 %. */
export const MAX_RATE_BP = 10_000;

export type MoneyErrorCode = "out_of_range" | "invalid_rate";

export class MoneyError extends Error {
  constructor(readonly code: MoneyErrorCode) {
    super(code);
    this.name = "MoneyError";
  }
}

export interface Totals {
  base_cents: number;
  iva_cents: number;
  irpf_cents: number;
  total_cents: number;
}

/** `n / d` rounded half away from zero. `d` must be positive. */
function roundDiv(n: bigint, d: bigint): bigint {
  const quotient = n / d; // truncates toward zero
  const remainder = n % d;
  const absRemainder = remainder < 0n ? -remainder : remainder;
  if (2n * absRemainder >= d) return quotient + (n < 0n ? -1n : 1n);
  return quotient;
}

function toBig(value: number): bigint {
  if (!Number.isSafeInteger(value)) throw new MoneyError("out_of_range");
  return BigInt(value);
}

function inRange(value: bigint): number {
  const abs = value < 0n ? -value : value;
  if (abs > BigInt(MAX_AMOUNT)) throw new MoneyError("out_of_range");
  return Number(value);
}

/** Amount of one line: quantity × unit price, rounded to the cent. */
export function lineAmount(quantityMilli: number, unitPriceCents: number): number {
  return inRange(roundDiv(toBig(quantityMilli) * toBig(unitPriceCents), 1000n));
}

/** `rateBp` basis points of `baseCents`, rounded to the cent. */
export function percentage(baseCents: number, rateBp: number): number {
  if (!Number.isInteger(rateBp) || rateBp < 0 || rateBp > MAX_RATE_BP) {
    throw new MoneyError("invalid_rate");
  }
  return inRange(roundDiv(toBig(baseCents) * BigInt(rateBp), 10_000n));
}

/** Tax base, VAT, IRPF withholding and total: `total = base + IVA − IRPF`. */
export function totals(lineAmounts: readonly number[], ivaBp: number, irpfBp: number): Totals {
  let base = 0n;
  for (const amount of lineAmounts) base += toBig(amount);
  const base_cents = inRange(base);
  const iva_cents = percentage(base_cents, ivaBp);
  const irpf_cents = percentage(base_cents, irpfBp);
  const total_cents = inRange(BigInt(base_cents) + BigInt(iva_cents) - BigInt(irpf_cents));
  return { base_cents, iva_cents, irpf_cents, total_cents };
}

/** Spanish formatting with two decimals: `123456` → `"1.234,56"`. */
export function formatCents(cents: number): string {
  const value = toBig(cents);
  const abs = value < 0n ? -value : value;
  const units = (abs / 100n).toString().replace(/\B(?=(\d{3})+$)/g, ".");
  const decimals = (abs % 100n).toString().padStart(2, "0");
  return `${value < 0n ? "-" : ""}${units},${decimals}`;
}

/** Amount with the euro sign, e.g. `"1.234,56 €"` (non-breaking space). */
export function formatEuros(cents: number): string {
  return `${formatCents(cents)} €`;
}
