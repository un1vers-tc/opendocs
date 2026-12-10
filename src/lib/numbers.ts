/**
 * Numbers typed by the user, Spanish style: "15,50", "1.234,5", "1500".
 * A dot is also accepted as the decimal mark ("15.50", common on phone
 * keyboards) unless it clearly groups thousands ("1.500", "12.345.678").
 */
import { MAX_AMOUNT } from "./money";

export type ParseError = "empty" | "number_format" | "too_many_decimals" | "amount_out_of_range";
export type Parsed = { ok: true; value: number } | { ok: false; error: ParseError };

/** Parses a decimal into an integer of `scale` decimals (2 → cents, 3 → thousandths). */
export function parseScaled(input: string, scale: number): Parsed {
  let text = input.replace(/[\s €]/g, "");
  if (!text) return { ok: false, error: "empty" };
  let negative = false;
  if (text.startsWith("-") || text.startsWith("−")) {
    negative = true;
    text = text.slice(1);
  }
  if (!/^[\d.,]+$/.test(text) || !/\d/.test(text)) return { ok: false, error: "number_format" };

  const lastComma = text.lastIndexOf(",");
  const lastDot = text.lastIndexOf(".");
  let whole: string;
  let fraction: string;
  if (lastComma >= 0 && lastDot >= 0) {
    // Both marks: the last one is the decimal mark, the other groups thousands.
    const decimal = Math.max(lastComma, lastDot);
    const group = decimal === lastComma ? "." : ",";
    whole = text.slice(0, decimal);
    fraction = text.slice(decimal + 1);
    if (!new RegExp(`^\\d{1,3}(\\${group}\\d{3})*$`).test(whole)) {
      return { ok: false, error: "number_format" };
    }
    whole = whole.split(group).join("");
  } else if (lastComma >= 0) {
    [whole = "", fraction = ""] = text.split(",");
    if (text.split(",").length > 2) return { ok: false, error: "number_format" };
  } else if (lastDot >= 0 && /^\d{1,3}(\.\d{3})+$/.test(text)) {
    whole = text.split(".").join("");
    fraction = "";
  } else if (lastDot >= 0) {
    [whole = "", fraction = ""] = text.split(".");
    if (text.split(".").length > 2) return { ok: false, error: "number_format" };
  } else {
    whole = text;
    fraction = "";
  }
  if (!/^\d*$/.test(whole) || !/^\d*$/.test(fraction) || (!whole && !fraction)) {
    return { ok: false, error: "number_format" };
  }
  if (fraction.length > scale) return { ok: false, error: "too_many_decimals" };

  const digits = (whole || "0") + fraction.padEnd(scale, "0");
  const value = Number(digits);
  if (!Number.isSafeInteger(value) || value > MAX_AMOUNT) {
    return { ok: false, error: "amount_out_of_range" };
  }
  return { ok: true, value: negative && value !== 0 ? -value : value };
}

/** "15,50" → 1550 cents. */
export const parseCents = (input: string): Parsed => parseScaled(input, 2);

/** "12,5" → 12500 thousandths (quantities). */
export const parseMilli = (input: string): Parsed => parseScaled(input, 3);

/** 12500 → "12,5"; 1000 → "1"; 1234567 → "1.234,567". For quantities in forms. */
export function formatMilli(milli: number): string {
  const negative = milli < 0;
  const abs = Math.abs(milli);
  const whole = Math.trunc(abs / 1000)
    .toString()
    .replace(/\B(?=(\d{3})+$)/g, ".");
  const fraction = (abs % 1000).toString().padStart(3, "0").replace(/0+$/, "");
  return `${negative ? "-" : ""}${whole}${fraction ? `,${fraction}` : ""}`;
}

/** Rate in basis points as a Spanish percentage number: 2100 → "21", 1050 → "10,5". */
export function formatPercent(bp: number): string {
  const whole = Math.trunc(bp / 100);
  const fraction = (bp % 100).toString().padStart(2, "0").replace(/0+$/, "");
  return fraction ? `${whole},${fraction}` : String(whole);
}
