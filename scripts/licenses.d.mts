/** Types for scripts/licenses.mjs (used by src/app/licenseTargets.test.ts). */
export const LIST_FILE: string;
export const NOTICES_FILE: string;
export const SHIPPED_TARGETS: string[];
export const BUILT_TARGETS: string[];
export function workflowTargets(yaml: string): Set<string>;
export function isAllowed(expression: string | undefined): boolean;
