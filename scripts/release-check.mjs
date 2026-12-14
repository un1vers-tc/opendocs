#!/usr/bin/env node
// Checks a release tag before .github/workflows/release.yml builds anything
// (task 5.8). Every release must install over the previous one, keeping the data:
//   - the tag is vX.Y.Z and equals the app version (tauri.conf.json,
//     package.json and Cargo.toml agree; see android-version.mjs);
//   - its versionCode is higher than that of every earlier vX.Y.Z tag, so
//     Android accepts the update (and the .deb and NSIS see a newer version);
//   - the identifier stays es.opendocx.app and the product name opendocx: they
//     name the data folder, the APK, the NSIS registry key and the .deb package;
//   - NSIS stays per-user (another installMode installs a second copy);
//   - there is no network auto-update (no updater plugin or updater artifacts).
//
//   node scripts/release-check.mjs v0.2.0    earlier tags come from `git tag`
//
// Prints the versionCode when the release is fine; exits 1 with every problem.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { readVersions, versionCode, versionProblems } from "./android-version.mjs";

export const IDENTIFIER = "es.opendocx.app";
export const PRODUCT_NAME = "opendocx";
const RELEASE_TAG = /^v(\d+\.\d+\.\d+)$/;

/**
 * Version of the highest earlier release tag; tags that are not vX.Y.Z are
 * skipped (release.yml refuses them, so nothing was released from them).
 */
export function previousRelease(tags, current) {
  let best;
  for (const raw of tags) {
    const tag = raw.trim();
    const match = RELEASE_TAG.exec(tag);
    if (!match || tag === current) continue;
    let code;
    try {
      code = versionCode(match[1]);
    } catch {
      continue;
    }
    if (!best || code > best.code) best = { version: match[1], code };
  }
  return best?.version;
}

/**
 * Problems with releasing `tag`, empty when it can be built.
 * `repo`: what readRepo() returns (versions and the files that set the ids).
 */
export function releaseProblems(tag, tags, repo) {
  const problems = [];
  const match = RELEASE_TAG.exec(tag);
  if (!match) {
    problems.push(`tag "${tag}" must be vX.Y.Z, e.g. v0.2.0`);
  } else if (match[1] !== repo.versions.tauri) {
    problems.push(`tag ${tag} does not match the app version ${repo.versions.tauri} (tauri.conf.json)`);
  }
  const previous = previousRelease(tags, tag);
  problems.push(...versionProblems(repo.versions, previous));

  const conf = repo.tauriConf;
  if (conf.identifier !== IDENTIFIER) {
    problems.push(`tauri.conf.json identifier is "${conf.identifier}": it must stay ${IDENTIFIER}`);
  }
  if (conf.productName !== PRODUCT_NAME) {
    problems.push(`tauri.conf.json productName is "${conf.productName}": it must stay ${PRODUCT_NAME}`);
  }
  if (repo.androidId !== IDENTIFIER) {
    problems.push(`Android applicationId is "${repo.androidId}": it must stay ${IDENTIFIER}`);
  }
  const installMode = conf.bundle?.windows?.nsis?.installMode;
  if (installMode !== undefined && installMode !== "currentUser") {
    problems.push(`NSIS installMode is "${installMode}": it must stay currentUser`);
  }
  if (conf.plugins?.updater !== undefined || conf.bundle?.createUpdaterArtifacts) {
    problems.push("tauri.conf.json configures the updater: opendocx has no network auto-update");
  }
  if (/tauri-plugin-updater/.test(repo.cargoToml) || /plugin-updater/.test(repo.packageJson)) {
    problems.push("the updater plugin is a dependency: opendocx has no network auto-update");
  }
  return problems;
}

/** What the checks read from the repository at `root`. */
export function readRepo(root) {
  const text = (path) => readFileSync(join(root, path), "utf8");
  const gradle = text("src-tauri/gen/android/app/build.gradle.kts");
  return {
    versions: readVersions(root),
    tauriConf: JSON.parse(text("src-tauri/tauri.conf.json")),
    androidId: /^\s*applicationId\s*=\s*"([^"]+)"/m.exec(gradle)?.[1],
    cargoToml: text("src-tauri/Cargo.toml"),
    packageJson: text("package.json"),
  };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const tag = process.argv[2] ?? "";
  const tags = execFileSync("git", ["tag", "--list", "v*"], { cwd: root, encoding: "utf8" }).split("\n");
  const repo = readRepo(root);
  const problems = releaseProblems(tag, tags, repo);
  if (problems.length > 0) {
    for (const problem of problems) console.error(`release-check: ${problem}`);
    process.exit(1);
  }
  const previous = previousRelease(tags, tag);
  console.error(`release-check: ${tag} follows ${previous ? `v${previous}` : "no earlier release"}`);
  console.log(versionCode(repo.versions.tauri));
}
