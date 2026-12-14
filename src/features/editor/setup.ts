/** Extensions of the document editor (TipTap 3 core + MIT extensions only). */
import type { AnyExtension, Extensions } from "@tiptap/core";
import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { TableKit } from "@tiptap/extension-table";
import TextAlign from "@tiptap/extension-text-align";
import { FontFamily, FontSize, TextStyle } from "@tiptap/extension-text-style";
import StarterKit from "@tiptap/starter-kit";
import { es } from "../../lib/i18n/es";
import { FindReplace } from "./findReplace";
import { ParagraphLayout } from "./layout";

/**
 * Fonts. Liberation fonts are metric-compatible with the Microsoft ones, so a
 * document looks the same when it is opened in Word with Arial / Times / Courier.
 */
export const FONTS = [
  { id: "sans", label: "Arial", stack: '"Liberation Sans", Arial, Helvetica, sans-serif' },
  { id: "serif", label: "Times New Roman", stack: '"Liberation Serif", "Times New Roman", Times, serif' },
  { id: "mono", label: "Courier New", stack: '"Liberation Mono", "Courier New", Courier, monospace' },
] as const;

export const DEFAULT_FONT = FONTS[0];
export const FONT_SIZES_PT = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72] as const;
export const DEFAULT_SIZE_PT = 12;

/** The font entry of a stored `font-family` value (the first family decides). */
export function fontOf(stack: string | null | undefined): (typeof FONTS)[number] {
  if (!stack) return DEFAULT_FONT;
  const first = stack.split(",")[0]?.replaceAll('"', "").trim().toLowerCase() ?? "";
  return (
    FONTS.find((f) => f.stack.split(",")[0]?.replaceAll('"', "").toLowerCase() === first) ??
    FONTS.find((f) => f.label.toLowerCase() === first) ??
    DEFAULT_FONT
  );
}

/** Only embedded images: an `<img src="https://…">` pasted from a web page would use the network. */
const EmbeddedImage = Image.extend({
  parseHTML() {
    return [{ tag: 'img[src^="data:image/"]' }];
  },
});

export function editorExtensions(): Extensions {
  const list: AnyExtension[] = [
    StarterKit.configure({
      heading: { levels: [1, 2, 3] },
      link: { openOnClick: false, autolink: true, defaultProtocol: "https" },
    }),
    TextStyle,
    FontFamily,
    FontSize,
    TextAlign.configure({ types: ["heading", "paragraph"], alignments: ["left", "center", "right", "justify"] }),
    ParagraphLayout,
    EmbeddedImage.configure({ allowBase64: true }),
    TableKit.configure({ table: { resizable: false } }),
    Placeholder.configure({ placeholder: es.editor.placeholder }),
    FindReplace,
  ];
  return list;
}
