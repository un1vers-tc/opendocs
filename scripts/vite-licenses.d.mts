/** Types for scripts/vite-licenses.mjs (used by vite.config.ts and its test). */
import type { Plugin } from "vite";
export function packageOf(id: string): string | null;
export function listedPackages(notices: string): Set<string>;
export default function licensesGuard(): Plugin;
