#!/usr/bin/env node
// Licence gate for opendocx (GPL-3.0-or-later).
// Lists every npm and Cargo dependency, writes THIRD_PARTY_LICENSES.md and
// exits with code 1 if any dependency has a licence that is not on the
// allowlist below. Run with: pnpm licenses:check
// It also writes THIRD_PARTY_NOTICES.txt: the licence texts and NOTICE files
// shipped by each dependency, which the installers carry (Apache-2.0 §4, MIT).
// Regenerate THIRD_PARTY_LICENSES.md on Linux x64 (as CI does): pnpm lists only
// the optional packages installed for the current platform.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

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
  return execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
}

function npmPackages() {
  const byLicense = JSON.parse(run("pnpm", ["licenses", "list", "--json"]));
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

/** Targets opendocx is built for (Linux, Windows, Android). */
const TARGETS = [
  "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc",
  "aarch64-linux-android", "armv7-linux-androideabi", "i686-linux-android", "x86_64-linux-android",
];

function cargoPackages() {
  const meta = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"]));
  // Crates that only other platforms use (macOS, WebAssembly…) are never built
  // or shipped: listed, but not gated. Example: webpki-root-certs (CDLA-Permissive-2.0),
  // a WebAssembly-only dependency of rustls-platform-verifier (AI help).
  const filter = TARGETS.flatMap((t) => ["--filter-platform", t]);
  const built = new Set(
    JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked", ...filter])).packages.map((p) => p.id),
  );
  return meta.packages
    .filter((p) => p.source !== null) // skip our own workspace crates
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? "",
      dirs: [dirname(p.manifest_path)],
      built: built.has(p.id),
    }));
}

const NOTICE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)/i;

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
      if (statSync(path).isFile()) texts.push(readFileSync(path, "utf8").replace(/\r\n/g, "\n").trim());
    }
  }
  return texts;
}

/** One block per distinct text, naming every package that ships it. */
function notices(rows) {
  const users = new Map();
  const without = [];
  for (const r of rows) {
    const texts = noticeTexts(r.dirs);
    if (texts.length === 0) without.push(r);
    for (const text of texts) {
      if (!users.has(text)) users.set(text, new Set());
      users.get(text).add(`${r.name} ${r.version}`);
    }
  }
  const line = "=".repeat(78);
  const blocks = [...users.entries()]
    .map(([text, names]) => ({ text, names: [...names].sort((a, b) => a.localeCompare(b, "en")) }))
    .sort((a, b) => a.names[0].localeCompare(b.names[0], "en"))
    .map((b) => `${line}\n${b.names.join(", ")}\n${line}\n\n${b.text}\n`);
  const fonts = readFileSync("crates/export/fonts/OFL.txt", "utf8").replace(/\r\n/g, "\n").trim();
  const dict = readFileSync("crates/export/dict/NOTICE.txt", "utf8").replace(/\r\n/g, "\n").trim();
  return `Third-party licence texts and notices for opendocx

Generated by \`pnpm licenses:check\` (scripts/licenses.mjs). Do not edit by hand.
opendocx is GPL-3.0-or-later (see LICENSE). The list of packages and their
licences is in THIRD_PARTY_LICENSES.md; the texts they ship are below.

${line}
Liberation Sans, Serif and Mono fonts (embedded in the PDF exporter)
${line}

${fonts}

${line}
Spanish spell-check dictionary (built into the app)
${line}

${dict}

${blocks.join("\n")}
${line}
Packages that ship no licence file (their SPDX licence applies as published;
the full Apache-2.0 and MIT texts are above, shipped by other packages)
${line}

${without
  .sort((a, b) => a.name.localeCompare(b.name, "en"))
  .map((r) => `${r.name} ${r.version}: ${r.license || "UNKNOWN"}`)
  .join("\n")}
`;
}

function table(rows) {
  const sorted = [...rows].sort(
    (a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version, "en"),
  );
  return [
    "| Package | Version | Licence |",
    "|---|---|---|",
    ...sorted.map((r) => `| ${r.name} | ${r.version} | ${r.license || "UNKNOWN"} |`),
  ].join("\n");
}

function main() {
  const npm = npmPackages();
  const cargo = cargoPackages();
  const text = `# Third-party licences

Generated by \`pnpm licenses:check\` (scripts/licenses.mjs). Do not edit by hand.

opendocx is licensed under GPL-3.0-or-later. Every dependency below has a licence
that can be combined with it; the check fails when one does not. This list covers
build tools and development dependencies as well as what is shipped. Crates used
only on other platforms (macOS, WebAssembly) are listed but never built, and not checked.

Fonts: Arial is not bundled. Liberation Sans, Serif and Mono 2.x (SIL OFL-1.1,
© 2012 Red Hat, Inc., © 2010 Google Corporation) are embedded in the PDF exporter as
metric-compatible fonts; their licence text is in crates/export/fonts/OFL.txt.

Spell-check dictionary: es_ES from the RLA-ES project (GPL-3.0-or-later OR
LGPL-3.0-or-later OR MPL-1.1-or-later, used under GPL-3.0-or-later); see
crates/export/dict/NOTICE.txt.

## npm packages (${npm.length})

${table(npm)}

## Cargo crates (${cargo.length})

${table(cargo)}
`;
  writeFileSync("THIRD_PARTY_LICENSES.md", text);
  writeFileSync("THIRD_PARTY_NOTICES.txt", notices([...npm, ...cargo]));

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
    for (const r of bad) console.error(`  [${r.kind}] ${r.name} ${r.version}: ${r.license || "UNKNOWN"}`);
    process.exit(1);
  }
  console.log(`Licences OK: ${npm.length} npm packages, ${cargo.length} crates.`);
}

// Run only when executed directly (works on Windows and with spaces in the path).
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
