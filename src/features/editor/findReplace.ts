/**
 * Find and replace as a ProseMirror plugin. Matches live inside one text block
 * (they never span paragraphs); every match is highlighted and the current one
 * has its own style. The highlight is never colour alone: the current match
 * is also outlined (see EditorScreen.svelte).
 */
import { Extension, type CommandProps } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

export interface Match {
  from: number;
  to: number;
}

export interface SearchState {
  term: string;
  caseSensitive: boolean;
  matches: Match[];
  /** Index in `matches`, or -1. */
  current: number;
}

export const searchKey = new PluginKey<SearchState>("opendocxSearch");

/** Placeholder for non-text inline nodes (images), so a match never crosses them. */
const BREAK = "\u0000";

function fold(text: string, caseSensitive: boolean): string {
  return caseSensitive ? text : text.toLocaleLowerCase("es");
}

/** All matches of `term` in the document, in order. */
export function findMatches(doc: PMNode, term: string, caseSensitive: boolean): Match[] {
  if (term === "") return [];
  const needle = fold(term, caseSensitive);
  const matches: Match[] = [];
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    let text = "";
    const starts: number[] = [];
    node.forEach((child, offset) => {
      const start = pos + 1 + offset;
      if (child.isText) {
        for (let i = 0; i < child.text!.length; i++) starts.push(start + i);
        text += child.text;
      } else {
        starts.push(start);
        text += BREAK;
      }
    });
    const haystack = fold(text, caseSensitive);
    // toLocaleLowerCase can change the length (e.g. "İ"); then fall back to exact positions.
    if (haystack.length !== text.length) return false;
    for (let at = haystack.indexOf(needle); at !== -1; at = haystack.indexOf(needle, at + 1)) {
      const first = starts[at];
      const last = starts[at + needle.length - 1];
      if (first !== undefined && last !== undefined) matches.push({ from: first, to: last + 1 });
    }
    return false;
  });
  return matches;
}

function build(doc: PMNode, term: string, caseSensitive: boolean, current: number): SearchState {
  const matches = findMatches(doc, term, caseSensitive);
  return {
    term,
    caseSensitive,
    matches,
    current: matches.length === 0 ? -1 : Math.min(Math.max(current, 0), matches.length - 1),
  };
}

type Meta = { term: string; caseSensitive: boolean } | { current: number } | { after: number };

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    findReplace: {
      /** Sets the search text and highlights the matches. Empty text clears it. */
      setSearch: (term: string, caseSensitive?: boolean) => ReturnType;
      findNext: () => ReturnType;
      findPrevious: () => ReturnType;
      replaceCurrent: (replacement: string) => ReturnType;
      replaceAll: (replacement: string) => ReturnType;
    };
  }
}

export const FindReplace = Extension.create({
  name: "findReplace",

  addProseMirrorPlugins() {
    return [
      new Plugin<SearchState>({
        key: searchKey,
        state: {
          init: (_, state) => build(state.doc, "", false, -1),
          apply(tr, old, _prev, next) {
            const meta = tr.getMeta(searchKey) as Meta | undefined;
            if (meta && "term" in meta) return build(next.doc, meta.term, meta.caseSensitive, 0);
            if (meta && "current" in meta) return { ...old, current: meta.current };
            if (meta && "after" in meta) {
              // After a replacement, go on with the first match past the new text.
              const rebuilt = build(next.doc, old.term, old.caseSensitive, 0);
              const index = rebuilt.matches.findIndex((m) => m.from >= meta.after);
              return { ...rebuilt, current: rebuilt.matches.length === 0 ? -1 : Math.max(index, 0) };
            }
            if (!tr.docChanged || old.term === "") return old;
            return build(next.doc, old.term, old.caseSensitive, old.current);
          },
        },
        props: {
          decorations(state) {
            const s = searchKey.getState(state);
            if (!s || s.matches.length === 0) return DecorationSet.empty;
            return DecorationSet.create(
              state.doc,
              s.matches.map((m, i) =>
                Decoration.inline(m.from, m.to, {
                  class: i === s.current ? "find-match find-current" : "find-match",
                }),
              ),
            );
          },
        },
      }),
    ];
  },

  addCommands() {
    const move = (delta: 1 | -1) => () => ({ state, tr, dispatch }: CommandProps) => {
      const s = searchKey.getState(state);
      if (!s || s.matches.length === 0) return false;
      const current = (s.current + delta + s.matches.length) % s.matches.length;
      if (dispatch) dispatch(tr.setMeta(searchKey, { current }));
      return true;
    };
    return {
      setSearch:
        (term: string, caseSensitive = false) =>
        ({ tr, dispatch }) => {
          if (dispatch) dispatch(tr.setMeta(searchKey, { term, caseSensitive }));
          return true;
        },
      findNext: move(1),
      findPrevious: move(-1),
      replaceCurrent:
        (replacement: string) =>
        ({ state, tr, dispatch }) => {
          const s = searchKey.getState(state);
          const match = s?.matches[s.current];
          if (!s || !match) return false;
          if (dispatch) {
            // insertText keeps the marks (bold, font…) of the replaced text.
            tr.insertText(replacement, match.from, match.to);
            tr.setMeta(searchKey, { after: match.from + replacement.length });
            dispatch(tr);
          }
          return true;
        },
      replaceAll:
        (replacement: string) =>
        ({ state, tr, dispatch }) => {
          const s = searchKey.getState(state);
          if (!s || s.matches.length === 0) return false;
          if (dispatch) {
            // From the end, so earlier positions stay valid.
            for (const m of [...s.matches].reverse()) tr.insertText(replacement, m.from, m.to);
            dispatch(tr);
          }
          return true;
        },
    };
  },
});

/** Number of matches and the 1-based current one, for the "2 de 5" label. */
export function searchSummary(state: SearchState | undefined): { total: number; current: number } {
  return { total: state?.matches.length ?? 0, current: (state?.current ?? -1) + 1 };
}
