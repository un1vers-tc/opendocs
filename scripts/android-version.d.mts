/** Types for scripts/android-version.mjs (used by src/app/androidVersion.test.ts). */
export const MAX_VERSION_CODE: number;
export function versionCode(version: string): number;
export interface Versions {
  tauri: string;
  npm: string;
  cargo: string | undefined;
  pinnedCode: number | undefined;
}
export function readVersions(root: string): Versions;
export function versionProblems(versions: Versions, previous?: string): string[];
