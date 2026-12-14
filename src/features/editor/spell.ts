/**
 * Spell-check (task 4.7). The words of the document are sent to the Spanish
 * dictionary in Rust (`spell_check`) a moment after the user stops typing;
 * the wrong ones get a wavy underline (a shape, not only a colour) and
 * `aria-invalid="spelling"`. The spelling panel lists them in order, so every
 * suggestion can be reached with the keyboard.
 */
import { Extension, type CommandProps } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

export interface SpellOptions {
  /** Returns the words that are wrong. */
  check: (words: string[]) => Promise<string[]>;
  /** Wait after the last change, in ms. */
  delay: number;
}

export interface SpellError {
  word: string;
  from: number;
  to: number;
}

export interface SpellState {
  errors: SpellError[];
  decorations: DecorationSet;
}

export interface SpellStorage {
  /** word → correct, as answered by the dictionary. */
  known: Map<string, boolean>;
  /** Words to leave alone in this session («Omitir»). */
  ignored: Set<string>;
  enabled: boolean;
  /** Start of the word the spelling panel is showing. */
  current: number | null;
  /** A check is waiting or running. */
  pending: boolean;
  /** The dictionary could not be reached (browser preview, locked app). */
  unavailable: boolean;
  /** Some words must be asked again (removed from the personal dictionary). */
  recheck: boolean;
}

export const spellKey = new PluginKey<SpellState>("opendocxSpell");

/** Words sent to the dictionary in one call (the Rust side accepts 5000). */
export const CHUNK = 2000;

const WORD = /[\p{L}\p{M}\p{N}]+(?:['’][\p{L}\p{M}]+)*/gu;
/** Stands for text that is not checked (code, images), so words never cross it. */
const GAP = " ";

/** True when the word is not worth checking (one letter, contains digits). */
export function skipWord(word: string): boolean {
  return [...word].length < 2 || /\p{N}/u.test(word);
}

/** Every checkable word of the document with its position, in order. */
export function documentWords(doc: PMNode): SpellError[] {
  const out: SpellError[] = [];
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    if (node.type.spec.code) return false;
    let text = "";
    const starts: number[] = [];
    node.forEach((child, offset) => {
      const start = pos + 1 + offset;
      const code = child.marks.some((m) => m.type.spec.code);
      if (child.isText && !code) {
        const t = child.text ?? "";
        for (let i = 0; i < t.length; i++) starts.push(start + i);
        text += t;
      } else {
        for (let i = 0; i < child.nodeSize; i++) starts.push(start + i);
        text += GAP.repeat(child.nodeSize);
      }
    });
    for (const m of text.matchAll(WORD)) {
      const word = m[0];
      const from = starts[m.index];
      const last = starts[m.index + word.length - 1];
      if (from !== undefined && last !== undefined && !skipWord(word)) {
        out.push({ word, from, to: last + 1 });
      }
    }
    return false;
  });
  return out;
}

function build(doc: PMNode, storage: SpellStorage): SpellState {
  if (!storage.enabled) return { errors: [], decorations: DecorationSet.empty };
  const errors = documentWords(doc).filter(
    (w) => storage.known.get(w.word) === false && !storage.ignored.has(w.word),
  );
  return {
    errors,
    decorations: DecorationSet.create(
      doc,
      errors.map((e) =>
        Decoration.inline(e.from, e.to, {
          class: e.from === storage.current ? "spell-error spell-current" : "spell-error",
          "aria-invalid": "spelling",
        }),
      ),
    ),
  };
}

/** The spelling state of an editor state (empty when spell-check is off). */
export function spellState(state: EditorState): SpellState {
  return spellKey.getState(state) ?? { errors: [], decorations: DecorationSet.empty };
}

/** The first error at or after `pos`, going round to the first one. */
export function nextError(errors: readonly SpellError[], pos: number): SpellError | null {
  return errors.find((e) => e.to > pos) ?? errors[0] ?? null;
}

declare module "@tiptap/core" {
  interface Storage {
    spellCheck: SpellStorage;
  }
  interface Commands<ReturnType> {
    spellCheck: {
      /** The word is correct from now on (added to the personal dictionary). */
      markCorrect: (word: string) => ReturnType;
      /** The word must be checked again (removed from the personal dictionary). */
      forgetWord: (word: string) => ReturnType;
      /** Leaves the word alone until the document is closed. */
      ignoreWord: (word: string) => ReturnType;
      /** Marks the word the spelling panel shows (null: none). */
      setSpellCurrent: (from: number | null) => ReturnType;
      setSpellEnabled: (enabled: boolean) => ReturnType;
    };
  }
}

export const SpellCheck = Extension.create<SpellOptions, SpellStorage>({
  name: "spellCheck",

  addOptions() {
    return { check: async () => [], delay: 600 };
  },

  addStorage() {
    return {
      known: new Map(),
      ignored: new Set(),
      enabled: true,
      current: null,
      pending: true,
      unavailable: false,
      recheck: false,
    };
  },

  addCommands() {
    const refresh =
      (change: () => void) =>
      ({ tr, dispatch }: CommandProps) => {
        if (dispatch) {
          change();
          tr.setMeta(spellKey, "refresh");
        }
        return true;
      };
    return {
      markCorrect: (word: string) => refresh(() => this.storage.known.set(word, true)),
      forgetWord: (word: string) =>
        refresh(() => {
          this.storage.known.delete(word);
          this.storage.recheck = true;
        }),
      ignoreWord: (word: string) => refresh(() => this.storage.ignored.add(word)),
      setSpellCurrent: (from: number | null) => refresh(() => (this.storage.current = from)),
      setSpellEnabled: (enabled: boolean) => refresh(() => (this.storage.enabled = enabled)),
    };
  },

  addProseMirrorPlugins() {
    const storage = this.storage;
    const options = this.options;
    return [
      new Plugin<SpellState>({
        key: spellKey,
        state: {
          init: (_, state) => build(state.doc, storage),
          apply: (tr, old, _prev, next) =>
            tr.docChanged || tr.getMeta(spellKey) ? build(next.doc, storage) : old,
        },
        props: {
          decorations: (state) => spellKey.getState(state)?.decorations,
        },
        view(view) {
          let timer: ReturnType<typeof setTimeout> | undefined;
          let alive = true;

          async function run(): Promise<void> {
            if (!storage.enabled || storage.unavailable) {
              storage.pending = false;
              return;
            }
            const unknown = [...new Set(documentWords(view.state.doc).map((w) => w.word))].filter(
              (w) => !storage.known.has(w),
            );
            try {
              for (let i = 0; i < unknown.length; i += CHUNK) {
                const part = unknown.slice(i, i + CHUNK);
                const wrong = new Set(await options.check(part));
                for (const word of part) storage.known.set(word, !wrong.has(word));
              }
            } catch {
              // No dictionary (browser preview, locked app): no underlines.
              storage.unavailable = true;
            }
            storage.pending = false;
            if (alive) view.dispatch(view.state.tr.setMeta(spellKey, "refresh"));
          }

          const schedule = () => {
            storage.pending = true;
            clearTimeout(timer);
            timer = setTimeout(() => void run(), options.delay);
          };
          schedule();
          return {
            update(v, prev) {
              if (storage.recheck || !v.state.doc.eq(prev.doc)) {
                storage.recheck = false;
                schedule();
              }
            },
            destroy() {
              alive = false;
              clearTimeout(timer);
            },
          };
        },
      }),
    ];
  },
});
