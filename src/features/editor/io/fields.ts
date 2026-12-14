/**
 * Page-number fields in the header and footer of an editor document. The
 * user writes `{página}` (this page) and `{páginas}` (number of pages), with
 * or without accent, in any case: «Página {página} de {páginas}». The .docx
 * export turns them into Word's PAGE and NUMPAGES fields, the PDF into Typst
 * counters (crates/export/src/editor.rs) and a .docx import turns those
 * fields back into the words.
 */
export const PAGE_FIELD = "{página}";
export const PAGES_FIELD = "{páginas}";
/** The usual footer of a class paper. */
export const PAGE_X_OF_Y = `Página ${PAGE_FIELD} de ${PAGES_FIELD}`;

export type FieldPart = { text: string } | { field: "page" | "pages" };

const FIELD = /\{p[aá]gina(s?)\}/giu;

/** Splits one line into text and fields. */
export function splitFields(line: string): FieldPart[] {
  const parts: FieldPart[] = [];
  let last = 0;
  for (const match of line.matchAll(FIELD)) {
    const at = match.index ?? 0;
    if (at > last) parts.push({ text: line.slice(last, at) });
    parts.push({ field: match[1] ? "pages" : "page" });
    last = at + match[0].length;
  }
  if (last < line.length) parts.push({ text: line.slice(last) });
  return parts;
}

export const hasFields = (line: string): boolean => splitFields(line).some((p) => "field" in p);

/** Non-empty lines of a header or footer text. */
export function bandLines(text: string): string[] {
  return text.split(/\r\n|\r|\n/).filter((line) => line.trim() !== "");
}
