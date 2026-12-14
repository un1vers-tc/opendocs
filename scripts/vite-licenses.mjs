// Vite plugin for `pnpm build`: fails when the web bundle contains npm code
// that src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt does not list, so
// the app never ships code without its licence text (task 5.8b). Fix: make it a
// "dependencies" entry or add it to BUNDLED_DEV in scripts/licenses.mjs, then
// run pnpm licenses:check.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const NOTICES = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "src-tauri",
  "resources",
  "licenses",
  "THIRD_PARTY_NOTICES.txt",
);

/** npm package a bundled module comes from; null for the app's own files. */
export function packageOf(id) {
  const path = id.replace(/\\/g, "/");
  // Helpers the bundler adds, e.g. "\0vite/preload-helper.js", "\0rolldown/runtime.js".
  const helper = /^\0((?:@[^/]+\/)?[^/]+)\//.exec(path);
  if (helper) return helper[1];
  // The last node_modules folder names the package (pnpm nests them).
  const installed = /.*\/node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(path);
  return installed ? installed[1] : null;
}

/** npm packages listed in a THIRD_PARTY_NOTICES.txt text. */
export function listedPackages(notices) {
  return new Set([...notices.matchAll(/^npm: (\S+) /gm)].map((m) => m[1]));
}

export default function licensesGuard() {
  return {
    name: "opendocx-licenses",
    apply: "build",
    generateBundle(_options, bundle) {
      const listed = listedPackages(readFileSync(NOTICES, "utf8"));
      const missing = new Set();
      for (const output of Object.values(bundle)) {
        if (output.type !== "chunk") continue;
        for (const id of output.moduleIds) {
          const name = packageOf(id);
          if (name && !listed.has(name)) missing.add(name);
        }
      }
      if (missing.size > 0) {
        this.error(
          `npm code without its licence text in THIRD_PARTY_NOTICES.txt: ${[...missing].sort().join(", ")}. ` +
            "Add it to BUNDLED_DEV in scripts/licenses.mjs (or to dependencies) and run pnpm licenses:check.",
        );
      }
    },
  };
}
