/**
 * Weak-password check for copy files (REVIEW-phase3 M5). Mirrors
 * crates/core/src/password.rs (the authority: it also checks the
 * contractor's own details); both run tests/fixtures/passwords.json.
 */
import words from "../../crates/core/src/weak_passwords.txt?raw";

const SEQUENCES = [
  "01234567890123456789",
  "98765432109876543210",
  "abcdefghijklmnopqrstuvwxyz",
  "zyxwvutsrqponmlkjihgfedcba",
  "qwertyuiopasdfghjklzxcvbnm",
  "mnbvcxzlkjhgfdsapoiuytrewq",
  "1q2w3e4r5t6y7u8i9o0p",
  "qazwsxedcrfvtgbyhnujmikolp",
];

/** Lower case, accents removed, only ASCII letters and digits kept. */
export function normalize(text: string): string {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]/g, "");
}

const LISTED = words
  .split("\n")
  .map((line) => line.trim())
  .filter((line) => line && !line.startsWith("#"))
  .map(normalize);

function tokens(personal: readonly string[]): string[] {
  const own = personal.flatMap((value) => [
    normalize(value),
    normalize(value.split("@")[0] ?? ""),
    ...value.split(/\s+/).map(normalize),
  ]);
  const all = [...new Set([...LISTED, ...own].filter((token) => token.length >= 4))];
  return all.sort((a, b) => b.length - a.length || (a < b ? -1 : a > b ? 1 : 0));
}

function repeats(text: string): boolean {
  for (let k = 1; k <= text.length / 2; k++) {
    let same = true;
    for (let i = k; i < text.length && same; i++) same = text[i] === text[i % k];
    if (same) return true;
  }
  return false;
}

/** True when the password is easy to guess. `personal`: name, NIF, phone… */
export function isWeakPassword(password: string, personal: readonly string[] = []): boolean {
  let rest = normalize(password);
  for (const token of tokens(personal)) rest = rest.split(token).join("");
  return (
    new Set(rest).size < 4 ||
    SEQUENCES.some((row) => row.includes(rest)) ||
    repeats(rest) ||
    (rest.length < 12 && /^\d*$/.test(rest))
  );
}
