/** Paragraph layout: line spacing and indent (TipTap has neither for blocks). */
import { Extension, type CommandProps } from "@tiptap/core";

export const LINE_SPACINGS = ["1", "1.15", "1.5", "2"] as const;
export const MAX_INDENT = 8;
/** One indent step, like Word's 1.27 cm. */
export const INDENT_CM = 1.27;

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    paragraphLayout: {
      setLineSpacing: (value: string) => ReturnType;
      indent: () => ReturnType;
      outdent: () => ReturnType;
    };
  }
}

const BLOCKS = ["paragraph", "heading"];

export const ParagraphLayout = Extension.create({
  name: "paragraphLayout",

  addGlobalAttributes() {
    return [
      {
        types: BLOCKS,
        attributes: {
          lineHeight: {
            default: null,
            parseHTML: (element) => element.style.lineHeight || null,
            renderHTML: (attrs) => (attrs.lineHeight ? { style: `line-height: ${attrs.lineHeight}` } : {}),
          },
          indent: {
            default: 0,
            parseHTML: (element) => {
              const cm = parseFloat(element.style.marginLeft);
              return element.style.marginLeft.endsWith("cm") && cm > 0
                ? Math.min(MAX_INDENT, Math.round(cm / INDENT_CM))
                : 0;
            },
            renderHTML: (attrs) =>
              attrs.indent > 0
                ? { style: `margin-left: ${(attrs.indent * INDENT_CM).toFixed(2)}cm` }
                : {},
          },
        },
      },
    ];
  },

  addCommands() {
    const step = (delta: number) => () => (props: CommandProps) => {
      const { tr, state, dispatch } = props;
      const { from, to } = state.selection;
      let changed = false;
      state.doc.nodesBetween(from, to, (node, pos) => {
        if (!BLOCKS.includes(node.type.name)) return;
        const current = (node.attrs.indent as number) ?? 0;
        const next = Math.min(MAX_INDENT, Math.max(0, current + delta));
        if (next !== current) {
          if (dispatch) tr.setNodeMarkup(pos, undefined, { ...node.attrs, indent: next });
          changed = true;
        }
      });
      return changed;
    };
    return {
      setLineSpacing:
        (value: string) =>
        ({ commands }) =>
          BLOCKS.map((type) =>
            commands.updateAttributes(type, { lineHeight: value === "" ? null : value }),
          ).some(Boolean),
      indent: step(1),
      outdent: step(-1),
    };
  },
});
