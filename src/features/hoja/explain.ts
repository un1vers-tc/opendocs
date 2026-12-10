/** Plain-Spanish explanation of a formula error (engine error type → text). */
import { es } from "../../lib/i18n/es";

const known = es.hoja.errors;

export function errorExplanation(type: string): string {
  return type in known && type !== "generic"
    ? known[type as keyof typeof known]
    : known.generic;
}
