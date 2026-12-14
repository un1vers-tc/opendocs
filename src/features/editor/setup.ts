/** Extensions of the document editor (TipTap 3 core + MIT extensions only). */
import { Extension, type AnyExtension, type Extensions } from "@tiptap/core";
import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { TableKit } from "@tiptap/extension-table";
import TextAlign from "@tiptap/extension-text-align";
import { FontFamily, FontSize, TextStyle } from "@tiptap/extension-text-style";
import StarterKit from "@tiptap/starter-kit";
import { es } from "../../lib/i18n/es";
import { FindReplace } from "./findReplace";
import { ParagraphLayout } from "./layout";
import type { FontId } from "./odoc";
import { SpellCheck, type SpellOptions } from "./spell";

/**
 * Fonts. The Microsoft font is used when it is installed; otherwise the
 * Liberation font, which has the same letter widths, so the pages break the
 * same way (Arial is never bundled).
 */
export const FONTS: readonly { id: FontId; label: string; stack: string }[] = [
  { id: "sans", label: "Arial", stack: 'Arial, "Liberation Sans", Arimo, Helvetica, sans-serif' },
  {
    id: "serif",
    label: "Times New Roman",
    stack: '"Times New Roman", "Liberation Serif", Tinos, Times, serif',
  },
  {
    id: "mono",
    label: "Courier New",
    stack: '"Courier New", "Liberation Mono", Cousine, Courier, monospace',
  },
];

export const DEFAULT_FONT = FONTS[0]!;
export const FONT_SIZES_PT = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72] as const;

function families(stack: string): string[] {
  return stack.split(",").map((f) => f.replaceAll('"', "").replaceAll("'", "").trim().toLowerCase());
}

/** The font entry of a stored `font-family` value (its first family decides). */
export function fontOf(stack: string | null | undefined): (typeof FONTS)[number] {
  if (!stack) return DEFAULT_FONT;
  const first = families(stack)[0] ?? "";
  return FONTS.find((f) => families(f.stack).includes(first)) ?? DEFAULT_FONT;
}

export function fontById(id: FontId): (typeof FONTS)[number] {
  return FONTS.find((f) => f.id === id) ?? DEFAULT_FONT;
}

/** Only embedded images: an `<img src="https://…">` pasted from a web page would use the network. */
const EmbeddedImage = Image.extend({
  parseHTML() {
    return [{ tag: 'img[src^="data:image/"]' }];
  },
});

/** A link the document may keep: http(s) or mailto. */
export function isSafeHref(url: string): boolean {
  return /^(https?:\/\/[^\s]+|mailto:[^\s]+)$/i.test(url.trim());
}

/** Esc leaves the editing area (WCAG 2.1.2): the screen decides where focus goes. */
function escapeKey(onEscape: () => void): AnyExtension {
  return Extension.create({
    name: "opendocxEscape",
    addKeyboardShortcuts() {
      return {
        Escape: () => {
          onEscape();
          return true;
        },
      };
    },
  });
}

export function editorExtensions(options: {
  onEscape: () => void;
  spell?: SpellOptions;
}): Extensions {
  const list: AnyExtension[] = [
    StarterKit.configure({
      heading: { levels: [1, 2, 3] },
      link: {
        openOnClick: false,
        autolink: true,
        defaultProtocol: "https",
        protocols: ["mailto"],
        // Web pages and e-mail only: never javascript:, file: or app links.
        isAllowedUri: (url) => isSafeHref(url),
      },
    }),
    TextStyle,
    FontFamily,
    FontSize,
    TextAlign.configure({
      types: ["heading", "paragraph"],
      alignments: ["left", "center", "right", "justify"],
    }),
    ParagraphLayout,
    EmbeddedImage.configure({ allowBase64: true }),
    TableKit.configure({ table: { resizable: false } }),
    Placeholder.configure({ placeholder: es.editor.placeholder }),
    FindReplace,
    escapeKey(options.onEscape),
  ];
  if (options.spell) list.push(SpellCheck.configure(options.spell));
  return list;
}
