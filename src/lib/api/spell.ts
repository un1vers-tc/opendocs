/** Spanish spell-check and personal dictionary (src-tauri/src/spell.rs). */
import { call } from "./client";

/** The words that are wrong (at most 5000 words per call). */
export const spellCheck = (words: string[]) => call<string[]>("spell_check", { words });
/** Suggestions for one word, best first. */
export const spellSuggest = (word: string) => call<string[]>("spell_suggest", { word });
/** Words of the personal dictionary, in alphabetical order. */
export const personalWords = () => call<string[]>("spell_personal");
export const addPersonalWord = (word: string) => call<void>("spell_add_word", { word });
export const removePersonalWord = (word: string) => call<void>("spell_remove_word", { word });
