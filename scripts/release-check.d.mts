/** Types for scripts/release-check.mjs (used by src/app/releaseCheck.test.ts). */
import type { Versions } from "./android-version.mjs";
export const IDENTIFIER: string;
export const PRODUCT_NAME: string;
export interface Repo {
  versions: Versions;
  tauriConf: {
    identifier?: string;
    productName?: string;
    plugins?: Record<string, unknown>;
    bundle?: {
      createUpdaterArtifacts?: unknown;
      windows?: { nsis?: { installMode?: string } };
    };
  };
  androidId: string | undefined;
  cargoToml: string;
  packageJson: string;
}
export function previousRelease(tags: string[], current: string): string | undefined;
export function releaseProblems(tag: string, tags: string[], repo: Repo): string[];
export function readRepo(root: string): Repo;
