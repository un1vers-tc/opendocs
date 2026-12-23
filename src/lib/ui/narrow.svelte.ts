/** True on a phone or a narrow window (the same width as in the styles: 40rem). */
const query = typeof matchMedia === "function" ? matchMedia("(max-width: 40rem)") : null;
let matches = $state(query?.matches ?? false);
query?.addEventListener("change", () => (matches = query.matches));

export function isNarrow(): boolean {
  return matches;
}
