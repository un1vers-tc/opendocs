/**
 * The look of an imported Word template, for its PDF (task 5.13).
 *
 * - `templateStyle`: the accent colour and font family of the template, so
 *   «PDF con mi plantilla» (opendocx's Typst layout) looks like it. The core
 *   keeps the colour only if it is readable on white (4.5:1).
 * - `liberationOnly`: the copy sent to LibreOffice for the exact PDF names
 *   only the bundled Liberation families (metric-compatible with Arial, Times
 *   New Roman and Courier New), so no other font, never Arial, ends up in it.
 */
import PizZip from "pizzip";

export interface TemplateStyle {
  /** `#rrggbb`, or null when the template has no colour of its own. */
  accent: string | null;
  font: "sans" | "serif";
}

const SERIF = /times|georgia|cambria|garamond|book ?antiqua|palatino|century|bookman|caladea|constantia|baskerville|serif/i;
const MONO = /mono|courier|consol|lucida console|menlo|monaco/i;
/** Symbol fonts draw bullets and ticks: renaming them would change the glyphs. */
const SYMBOL = /^(symbol|wingdings.*|webdings|opensymbol|marlett|mt extra)$/i;
const HEX = /^[0-9a-f]{6}$/i;

function text(zip: PizZip, name: string): string {
  return zip.file(name)?.asText() ?? "";
}

/** The `w:rPr` of the first style matching `test`. */
function styleRunProps(styles: string, test: (style: string) => boolean): string {
  for (const style of styles.match(/<w:style\b[\s\S]*?<\/w:style>/g) ?? []) {
    if (test(style)) return /<w:rPr>[\s\S]*?<\/w:rPr>/.exec(style)?.[0] ?? "";
  }
  return "";
}

function colour(xml: string): string | null {
  for (const match of xml.matchAll(/<w:color\b[^>]*\bw:val="([^"]*)"/g)) {
    const value = match[1] ?? "";
    if (HEX.test(value) && !/^0{6}$/.test(value)) return `#${value.toLowerCase()}`;
  }
  return null;
}

function fontName(rPr: string, theme: string): string | null {
  const fonts = /<w:rFonts\b[^>]*>/.exec(rPr)?.[0] ?? "";
  const ascii = /\bw:ascii="([^"]+)"/.exec(fonts)?.[1];
  if (ascii) return ascii;
  const themed = /\bw:asciiTheme="(major|minor)/.exec(fonts)?.[1];
  if (!themed) return null;
  const block = new RegExp(`<a:${themed}Font>[\\s\\S]*?</a:${themed}Font>`).exec(theme)?.[0] ?? "";
  return /<a:latin\b[^>]*\btypeface="([^"]+)"/.exec(block)?.[1] ?? null;
}

/** Accent colour and font family of a stored template (.docx bytes). */
export function templateStyle(bytes: Uint8Array): TemplateStyle {
  const zip = new PizZip(bytes);
  const styles = text(zip, "word/styles.xml");
  const theme = text(zip, "word/theme/theme1.xml");
  const heading = styleRunProps(styles, (s) => /w:styleId="(Heading1|Ttulo1|Titulo1|Title|Ttulo)"/.test(s) || /<w:name w:val="heading 1"/i.test(s));
  const accent = colour(heading) ?? colour(text(zip, "word/document.xml"));
  const normal = styleRunProps(styles, (s) => /w:default="1"/.test(s) && /w:type="paragraph"/.test(s));
  const defaults = /<w:rPrDefault>[\s\S]*?<\/w:rPrDefault>/.exec(styles)?.[0] ?? "";
  const name = fontName(normal, theme) ?? fontName(defaults, theme) ?? "";
  return { accent, font: SERIF.test(name) && !MONO.test(name) ? "serif" : "sans" };
}

/** The Liberation family that replaces `name` (symbol fonts are kept). */
export function liberationFor(name: string): string {
  const trimmed = name.trim();
  if (trimmed === "" || SYMBOL.test(trimmed) || /^Liberation /.test(trimmed)) return name;
  if (MONO.test(trimmed)) return "Liberation Mono";
  return SERIF.test(trimmed) ? "Liberation Serif" : "Liberation Sans";
}

/** Elements that name a font: run fonts, the font table and the theme fonts. */
const FONT_ELEMENT = /<(w:rFonts|w:font|a:latin|a:ea|a:cs|a:font)\b[^>]*>/g;
const FONT_ATTRIBUTE = /\b(w:ascii|w:hAnsi|w:cs|w:eastAsia|w:name|typeface)="([^"]*)"/g;

/** The same .docx with every font named as a Liberation family (see the top of this file). */
export function liberationOnly(bytes: Uint8Array): Uint8Array {
  const zip = new PizZip(bytes);
  for (const name of Object.keys(zip.files)) {
    if (!/^word\/(document|styles|numbering|fontTable|header\d*|footer\d*|footnotes|endnotes|theme\/theme\d*)\.xml$/.test(name)) continue;
    const xml = text(zip, name).replace(FONT_ELEMENT, (element) =>
      element.replace(FONT_ATTRIBUTE, (_, attribute: string, value: string) => `${attribute}="${liberationFor(value)}"`),
    );
    zip.file(name, xml);
  }
  return zip.generate({ type: "uint8array", compression: "DEFLATE" });
}
