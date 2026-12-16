#!/usr/bin/env node
// Licence gate for opendocx (GPL-3.0-or-later). Run with: pnpm licenses:check
//
// 1. Lists every npm and Cargo dependency (build tools included) in
//    THIRD_PARTY_LICENSES.md and exits 1 if one has a licence that is not on
//    the allowlist below.
// 2. Writes src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt: the full
//    licence texts and NOTICE files of everything the app ships (npm code in
//    the web bundle, crates linked into the app on Linux, Windows and Android,
//    fonts, dictionary, Android libraries). The installers and the APK carry it
//    (MIT, BSD, Apache-2.0 §4) and «Ajustes → Acerca de» shows it offline.
// 3. Exits 1 too when a generated file was out of date. It has been rewritten:
//    commit it. CI fails on stale files.
// Run it on Linux x64 (as CI does): pnpm lists only the optional packages
// installed for the current platform.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Generated files, relative to the repository root. */
export const LIST_FILE = "THIRD_PARTY_LICENSES.md";
export const NOTICES_FILE = "src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt";

/**
 * Platforms release.yml builds for: the crates linked for them are shipped.
 * src/app/licenseTargets.test.ts keeps this equal to the targets of
 * release.yml and android.yml.
 */
export const SHIPPED_TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "aarch64-linux-android"];

/**
 * Every target opendocx is built for (Linux, Windows, all Android ABIs).
 * The same test fails when a workflow builds for a target missing here.
 */
export const BUILT_TARGETS = [
  ...SHIPPED_TARGETS,
  "armv7-linux-androideabi",
  "i686-linux-android",
  "x86_64-linux-android",
];

/** Rust targets of the short names `tauri android build --target` takes. */
const TAURI_ANDROID = {
  aarch64: "aarch64-linux-android",
  armv7: "armv7-linux-androideabi",
  i686: "i686-linux-android",
  x86_64: "x86_64-linux-android",
};

/** Rust target of the machine a `runs-on:` label names. */
function hostTarget(runsOn) {
  if (/ubuntu|linux/i.test(runsOn)) return /arm/i.test(runsOn) ? "aarch64-unknown-linux-gnu" : "x86_64-unknown-linux-gnu";
  if (/windows/i.test(runsOn)) return /arm/i.test(runsOn) ? "aarch64-pc-windows-msvc" : "x86_64-pc-windows-msvc";
  if (/macos/i.test(runsOn)) return "aarch64-apple-darwin";
  return `unknown runner ${runsOn}`;
}

/**
 * Every Rust target a GitHub workflow builds for: `--target` of cargo and
 * tauri, `rustup target add`, `targets:` of the toolchain action, and the
 * runner's own target for builds without `--target`.
 */
export function workflowTargets(yaml) {
  const found = new Set();
  let runsOn = "";
  for (const raw of yaml.split(/\r?\n/)) {
    const line = raw.replace(/\s+#.*$/, "");
    const runner = /^\s*runs-on:\s*(\S+)/.exec(line);
    if (runner) runsOn = runner[1] ?? "";
    const toolchain = /^\s*targets:\s*(.+)$/.exec(line);
    if (toolchain) for (const t of (toolchain[1] ?? "").split(/[\s,]+/)) if (t) found.add(t);
    const rustup = /rustup\s+target\s+add\s+(.+)$/.exec(line);
    if (rustup) for (const t of (rustup[1] ?? "").split(/\s+/)) if (/^[\w.-]+$/.test(t)) found.add(t);
    const builds = /\b(?:tauri\s+(?:android\s+)?build|cargo\s+(?:build|test|clippy|check|run))\b/.test(line);
    if (!builds) continue;
    const android = /tauri\s+android\s+build/.test(line);
    const targets = [...line.matchAll(/--target[\s=]+([\w.-]+)/g)].map((m) => m[1] ?? "");
    for (const t of targets) found.add(android ? (TAURI_ANDROID[t] ?? t) : t);
    if (targets.length === 0) {
      if (android) for (const t of Object.values(TAURI_ANDROID)) found.add(t);
      else found.add(hostTarget(runsOn));
    }
  }
  return found;
}

/**
 * Dev dependencies whose code ends up in the web bundle: the Svelte runtime,
 * clsx (imported by it) and the small loaders that Vite and Rolldown add.
 * Production dependencies are all included. scripts/vite-licenses.mjs fails
 * `pnpm build` when the bundle holds an npm package missing from NOTICES_FILE.
 */
const BUNDLED_DEV = new Set(["svelte", "clsx", "vite", "rolldown"]);

/** SPDX identifiers that can be combined with GPL-3.0-or-later. */
const ALLOWED = new Set([
  "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Zlib",
  "MPL-2.0", "Unicode-3.0", "Unicode-DFS-2016", "CC0-1.0", "Unlicense", "BSL-1.0",
  "BlueOak-1.0.0", "Python-2.0", "CC-BY-4.0", "OFL-1.1",
  // The FSF lists the Python Software Foundation License 2.0 as GPL-compatible
  // (argparse: command-line parser of mammoth and markdown-it, not in the app bundle).
  "PSF-2.0",
  "GPL-3.0", "GPL-3.0-only", "GPL-3.0-or-later", "GPL-2.0-or-later",
  "LGPL-2.1-or-later", "LGPL-3.0", "LGPL-3.0-only", "LGPL-3.0-or-later",
]);

/**
 * Manual overrides: packages whose metadata names their licence imprecisely.
 * Each one says why; the licence comes from the package's own licence file.
 */
const CLARIFIED = {
  // package.json says "BSD"; its LICENSE file is the BSD-2-Clause text (dependency of mammoth through lop).
  "duck@0.1.12": "BSD-2-Clause",
};

/** True if the SPDX expression can be satisfied with allowed licences only. */
export function isAllowed(expression) {
  if (!expression) return false;
  const tokens = expression
    .replace(/\s*\/\s*/g, " OR ") // legacy "MIT/Apache-2.0"
    .replace(/[()]/g, " $& ")
    .trim()
    .split(/\s+/);
  let pos = 0;
  const peek = () => tokens[pos]?.toUpperCase();
  function factor() {
    if (tokens[pos] === "(") {
      pos++;
      const value = expr();
      pos++; // ")"
      return value;
    }
    const id = tokens[pos++];
    if (peek() === "WITH") pos += 2; // an exception only adds permissions
    return ALLOWED.has(id);
  }
  function term() {
    let value = factor();
    while (peek() === "AND") {
      pos++;
      value = factor() && value;
    }
    return value;
  }
  function expr() {
    let value = term();
    while (peek() === "OR") {
      pos++;
      value = term() || value;
    }
    return value;
  }
  const ok = expr();
  return ok && pos >= tokens.length;
}


function run(cmd, args) {
  return execFileSync(cmd, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
}

function read(path) {
  return readFileSync(join(ROOT, path), "utf8");
}

/** `pnpm licenses list`; `--prod` leaves out the dev dependencies. */
function npmPackages(prodOnly = false) {
  const byLicense = JSON.parse(run("pnpm", ["licenses", "list", "--json", ...(prodOnly ? ["--prod"] : [])]));
  const rows = [];
  for (const [license, packages] of Object.entries(byLicense)) {
    for (const p of packages) {
      rows.push({
        name: p.name,
        version: (p.versions ?? [p.version]).join(", "),
        license: (p.versions ?? [p.version]).map((v) => CLARIFIED[`${p.name}@${v}`]).find(Boolean) ?? license,
        dirs: p.paths ?? (p.path ? [p.path] : []),
      });
    }
  }
  return rows;
}

function cargoMetadata(targets = []) {
  const filters = targets.flatMap((t) => ["--filter-platform", t]);
  return JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked", ...filters]));
}

/** Third-party crates as rows (our own workspace crates are skipped). */
function crateRows(packages) {
  return packages
    .filter((p) => p.source !== null)
    .map((p) => ({ name: p.name, version: p.version, license: p.license ?? "", dirs: [dirname(p.manifest_path)] }));
}

/**
 * Packages linked into the app crate `root`: its normal dependencies, then
 * theirs, never following build or dev dependencies. Proc-macro crates count
 * (the code they generate is in the binary).
 */
export function shippedCrates(meta, root = "opendocx") {
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const start = meta.packages.find((p) => p.name === root && p.source === null)?.id;
  if (!start) throw new Error(`cargo metadata has no workspace crate "${root}"`);
  const seen = new Set([start]);
  const queue = [start];
  while (queue.length > 0) {
    for (const dep of nodes.get(queue.pop())?.deps ?? []) {
      const normal = (dep.dep_kinds ?? [{ kind: null }]).some((k) => k.kind === null);
      if (normal && !seen.has(dep.pkg)) {
        seen.add(dep.pkg);
        queue.push(dep.pkg);
      }
    }
  }
  return meta.packages.filter((p) => seen.has(p.id));
}

const NOTICE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)/i;

/** Line endings and trailing spaces normalised. */
function clean(text) {
  return text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trim();
}

/** Licence and notice files at the top of a package folder. */
function noticeTexts(dirs) {
  const texts = [];
  for (const dir of dirs) {
    let names = [];
    try {
      names = readdirSync(dir);
    } catch {
      continue;
    }
    for (const name of names.filter((n) => NOTICE_FILE.test(n)).sort()) {
      const path = join(dir, name);
      if (statSync(path).isFile()) texts.push(clean(readFileSync(path, "utf8")));
    }
  }
  return texts.filter(Boolean);
}

const RULE = "=".repeat(78);

/** Rule, one-line title, rule: where the app splits the file (src/features/ajustes/licenseTexts.ts). */
const HEADER = /^={78}\n.+\n={78}$/m;

/** A titled block of THIRD_PARTY_NOTICES.txt. */
export function section(title, text) {
  if (title.includes("\n") || HEADER.test(text)) {
    throw new Error(`notice block "${title.slice(0, 60)}" would break the section headers`);
  }
  return `${RULE}\n${title}\n${RULE}\n\n${text}\n`;
}

/** The licence of a row, as printed in the lists. */
const licenceOf = (r) => r.license || "UNKNOWN";
const byName = (a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version, "en");

/**
 * THIRD_PARTY_NOTICES.txt for the shipped rows: contents, fonts, dictionary,
 * Android libraries, the Apache-2.0 text, then one block per distinct licence
 * text naming every package that ships it.
 */
export function noticesText({ npm, crates, fonts, dict, android, apache }) {
  const users = new Map();
  const without = [];
  for (const r of [...npm, ...crates]) {
    const texts = noticeTexts(r.dirs);
    if (texts.length === 0) without.push(r);
    for (const text of texts) {
      // Copies that differ only in line wrapping or spacing count as one.
      const key = text.replace(/\s+/g, " ");
      if (!users.has(key)) users.set(key, { text, names: new Set() });
      users.get(key).names.add(`${r.name} ${r.version}`);
    }
  }
  const blocks = [...users.values()]
    .map((b) => ({ text: b.text, names: [...b.names].sort((x, y) => x.localeCompare(y, "en")) }))
    .sort((a, b) => a.names[0].localeCompare(b.names[0], "en") || a.text.localeCompare(b.text, "en"))
    .map((b) => section(b.names.join(", "), b.text));
  const contents = [
    "fonts: Liberation Sans, Serif and Mono 2.x (OFL-1.1)",
    "dictionary: es_ES from RLA-ES (GPL-3.0-or-later)",
    "android: AndroidX, Material Components, Kotlin and Jackson libraries, APK only (Apache-2.0)",
    ...[...npm].sort(byName).map((r) => `npm: ${r.name} ${r.version} (${licenceOf(r)})`),
    ...[...crates].sort(byName).map((r) => `crate: ${r.name} ${r.version} (${licenceOf(r)})`),
  ];
  return [
    `Third-party licence texts and notices for opendocx

Generated by \`pnpm licenses:check\` (scripts/licenses.mjs). Do not edit by hand.
opendocx is free software under GPL-3.0-or-later (see LICENSE). It contains the
third-party components listed below: the fonts and the dictionary, the npm
packages of the user interface and the Rust crates of the Linux, Windows and
Android builds. Their licence texts and notices follow, as the authors wrote
them.
`,
    section(`Contents (${contents.length} components)`, contents.join("\n")),
    section("Liberation Sans, Serif and Mono fonts (embedded in the PDF exporter)", fonts),
    section("Spanish spell-check dictionary (built into the app)", dict),
    section("Android libraries (inside the APK only)", android),
    section(
      "Apache License 2.0 (full text, for every component above or below licensed under Apache-2.0)",
      apache,
    ),
    ...blocks,
    section(
      "Packages that ship no licence file (their licence applies as published; the full Apache-2.0 text is above)",
      [...without].sort(byName).map((r) => `${r.name} ${r.version}: ${licenceOf(r)}`).join("\n") || "None.",
    ),
  ].join("\n");
}

function table(rows) {
  return [
    "| Package | Version | Licence |",
    "|---|---|---|",
    ...[...rows].sort(byName).map((r) => `| ${r.name} | ${r.version} | ${licenceOf(r)} |`),
  ].join("\n");
}

function listText(npm, cargo) {
  return `# Third-party licences

Generated by \`pnpm licenses:check\` (scripts/licenses.mjs). Do not edit by hand.

opendocx is licensed under GPL-3.0-or-later. Every dependency below has a licence
that can be combined with it; the check fails when one does not. This list covers
build tools and development dependencies as well as what is shipped. The full
licence texts and notices of the shipped code are in
${NOTICES_FILE}, which the installers, the APK and
«Ajustes → Acerca de» carry.
Crates used only on other platforms (macOS, WebAssembly) are listed but never built,
and not checked.

Fonts: Arial is not bundled. Liberation Sans, Serif and Mono 2.x (SIL OFL-1.1,
© 2012 Red Hat, Inc., © 2010 Google Corporation) are embedded in the PDF exporter as
metric-compatible fonts; their licence text is in crates/export/fonts/OFL.txt.

Spell-check dictionary: es_ES from the RLA-ES project (GPL-3.0-or-later OR
LGPL-3.0-or-later OR MPL-1.1-or-later, used under GPL-3.0-or-later); see
crates/export/dict/NOTICE.txt.

Android libraries inside the APK (AndroidX, Material Components, Kotlin, Jackson;
all Apache-2.0): see scripts/licenses/android.txt.

## npm packages (${npm.length})

${table(npm)}

## Cargo crates (${cargo.length})

${table(cargo)}
`;
}

/** Writes `text` to `path` unless it is already there; true when it changed. */
function update(path, text) {
  const full = join(ROOT, path);
  let old = null;
  try {
    old = readFileSync(full, "utf8");
  } catch {
    // missing: written below
  }
  if (old === text) return false;
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, text);
  return true;
}

function main() {
  const npm = npmPackages();
  // Crates that only other platforms use (macOS, WebAssembly…) are never built
  // or shipped: listed, but not gated. Example: webpki-root-certs
  // (CDLA-Permissive-2.0), a WebAssembly-only dependency of rustls-platform-verifier.
  const built = new Set(cargoMetadata(BUILT_TARGETS).packages.map((p) => p.id));
  const cargoMeta = cargoMetadata().packages;
  const cargo = crateRows(cargoMeta);
  const builtNames = new Set(cargoMeta.filter((p) => built.has(p.id)).map((p) => `${p.name}@${p.version}`));
  for (const r of cargo) r.built = builtNames.has(`${r.name}@${r.version}`);

  const bundledDev = npm.filter((r) => BUNDLED_DEV.has(r.name));
  const missingDev = [...BUNDLED_DEV].filter((name) => !bundledDev.some((r) => r.name === name));
  if (missingDev.length > 0) throw new Error(`BUNDLED_DEV packages not installed: ${missingDev.join(", ")}`);
  const shippedNpm = [...npmPackages(true), ...bundledDev];
  const shippedCrateRows = crateRows(shippedCrates(cargoMetadata(SHIPPED_TARGETS)));
  const tauri = shippedCrateRows.find((r) => r.name === "tauri");
  const apache = tauri && noticeTexts(tauri.dirs).find((t) => /^\s*Apache License\s+Version 2\.0/.test(t));
  if (!apache) throw new Error("the tauri crate ships no Apache-2.0 licence text");

  const stale = [
    [LIST_FILE, listText(npm, cargo)],
    [
      NOTICES_FILE,
      noticesText({
        npm: shippedNpm,
        crates: shippedCrateRows,
        fonts: clean(read("crates/export/fonts/OFL.txt")),
        dict: clean(read("crates/export/dict/NOTICE.txt")),
        android: clean(read("scripts/licenses/android.txt")),
        apache,
      }),
    ],
  ]
    .filter(([path, text]) => update(path, text))
    .map(([path]) => path);

  const bad = [
    ...npm.map((r) => ({ ...r, kind: "npm" })),
    ...cargo.map((r) => ({ ...r, kind: "cargo" })),
  ].filter((r) => !isAllowed(r.license));
  const notBuilt = bad.filter((r) => r.built === false);
  for (const r of notBuilt) {
    console.log(`Not checked (never built for opendocx targets): ${r.name} ${r.version}: ${r.license}`);
  }
  bad.splice(0, bad.length, ...bad.filter((r) => r.built !== false));
  if (bad.length > 0) {
    console.error("Licences not allowed for a GPL-3.0-or-later project:");
    for (const r of bad) console.error(`  [${r.kind}] ${r.name} ${r.version}: ${licenceOf(r)}`);
    process.exit(1);
  }
  if (stale.length > 0) {
    console.error(`Out of date, now regenerated: ${stale.join(", ")}. Commit them (CI fails on stale licence files).`);
    process.exit(1);
  }
  console.log(
    `Licences OK: ${npm.length} npm packages, ${cargo.length} crates; ` +
      `${shippedNpm.length} npm packages and ${shippedCrateRows.length} crates shipped.`,
  );
}

// Run only when executed directly (works on Windows and with spaces in the path).
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
