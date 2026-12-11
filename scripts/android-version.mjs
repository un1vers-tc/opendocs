#!/usr/bin/env node
// Android versionCode of this release. Tauri derives it from the app version
// (tauri.conf.json leaves bundle.android.versionCode unset on purpose):
//
//   versionCode = major * 1_000_000 + minor * 1_000 + patch
//
// Android installs an APK over the previous one only if it is signed with the
// same key AND its versionCode is higher. So: every release raises the version,
// minor and patch stay below 1000, and the version is plain X.Y.Z.
//
//   node scripts/android-version.mjs                    prints the versionCode
//   node scripts/android-version.mjs --previous 0.1.0   also fails unless it grows
//
// Exits 1 if tauri.conf.json, package.json and Cargo.toml disagree.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** Highest versionCode Google accepts. */
export const MAX_VERSION_CODE = 2_100_000_000;

/** versionCode for a plain `X.Y.Z` version (throws for anything else). */
export function versionCode(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(String(version));
  if (!match) throw new Error(`version "${version}" must be plain X.Y.Z (no pre-release suffix)`);
  const [major, minor, patch] = match.slice(1).map(Number);
  if (minor > 999 || patch > 999) throw new Error(`version "${version}": minor and patch must stay below 1000`);
  const code = major * 1_000_000 + minor * 1_000 + patch;
  if (code < 1 || code > MAX_VERSION_CODE) throw new Error(`version "${version}" gives versionCode ${code}, out of range`);
  return code;
}

/** The app version as written in the three places that carry it. */
export function readVersions(root) {
  const tauri = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
  const npm = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const cargoToml = readFileSync(join(root, "Cargo.toml"), "utf8");
  const section = cargoToml.split(/^\[workspace\.package\]\s*$/m)[1]?.split(/^\[/m)[0] ?? "";
  const cargo = /^version\s*=\s*"([^"]+)"/m.exec(section)?.[1];
  return {
    tauri: tauri.version,
    npm: npm.version,
    cargo,
    pinnedCode: tauri.bundle?.android?.versionCode,
  };
}

/** Problems with the release version, empty when it is fine. */
export function versionProblems(versions, previous) {
  const problems = [];
  if (versions.tauri !== versions.npm || versions.tauri !== versions.cargo) {
    problems.push(
      `versions differ: tauri.conf.json ${versions.tauri}, package.json ${versions.npm}, Cargo.toml ${versions.cargo}`,
    );
  }
  if (versions.pinnedCode !== undefined) {
    problems.push("tauri.conf.json sets bundle.android.versionCode: remove it, it must follow the version");
  }
  try {
    const code = versionCode(versions.tauri);
    if (previous !== undefined && code <= versionCode(previous)) {
      problems.push(`versionCode ${code} (${versions.tauri}) is not higher than ${previous}: Android would refuse the update`);
    }
  } catch (error) {
    problems.push(error.message);
  }
  return problems;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const at = process.argv.indexOf("--previous");
  const previous = at > 0 ? process.argv[at + 1] : undefined;
  const versions = readVersions(root);
  const problems = versionProblems(versions, previous);
  if (problems.length > 0) {
    for (const problem of problems) console.error(`android-version: ${problem}`);
    process.exit(1);
  }
  console.log(versionCode(versions.tauri));
}
