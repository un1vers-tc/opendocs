/** Word and character count of the document (task 4.6), like a word processor shows them. */
const WORD = /[\p{L}\p{M}\p{N}]+(?:['’.,-][\p{L}\p{M}\p{N}]+)*/gu;

export interface TextStats {
  words: number;
  /** Characters with spaces, without line breaks. */
  characters: number;
}

export function textStats(text: string): TextStats {
  return {
    words: text.match(WORD)?.length ?? 0,
    characters: [...text.replace(/\n/g, "")].length,
  };
}
