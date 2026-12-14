/** Number formats of the spreadsheet, Spanish style: 1.234,50 · 1.234,50 € · 15,00 % · 31/12/2026. */

export type FormatId = "auto" | "number" | "currency" | "percent" | "date";
export const FORMAT_IDS: readonly FormatId[] = ["auto", "number", "currency", "percent", "date"];

const NBSP = " ";
/** Day 0 of the engine (HyperFormula default null date). */
const EPOCH_UTC = Date.UTC(1899, 11, 30);

function grouped(value: number, decimals: number): string {
  const fixed = Math.abs(value).toFixed(decimals);
  const [whole = "0", fraction] = fixed.split(".");
  const text = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ".") + (fraction ? `,${fraction}` : "");
  // No "-0,00".
  return value < 0 && /[1-9]/.test(fixed) ? `-${text}` : text;
}

/** Day number of the engine → "dd/mm/aaaa". */
export function formatDate(serial: number): string {
  const date = new Date(EPOCH_UTC + Math.floor(serial) * 86_400_000);
  if (Number.isNaN(date.getTime())) return "";
  const dd = String(date.getUTCDate()).padStart(2, "0");
  const mm = String(date.getUTCMonth() + 1).padStart(2, "0");
  return `${dd}/${mm}/${String(date.getUTCFullYear()).padStart(4, "0")}`;
}

/** Plain number as typed in Spain: decimal comma, up to 10 decimals, no grouping. */
function plain(value: number): string {
  return String(Number(value.toPrecision(15))).replace(".", ",");
}

/** Text shown in the cell for a numeric result. */
export function formatNumber(value: number, format: FormatId): string {
  switch (format) {
    case "number":
      return grouped(value, 2);
    case "currency":
      return `${grouped(value, 2)}${NBSP}€`;
    case "percent":
      return `${grouped(value * 100, 2)}${NBSP}%`;
    case "date":
      return formatDate(value);
    default:
      return plain(value);
  }
}
