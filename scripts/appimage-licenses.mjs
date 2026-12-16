#!/usr/bin/env node
// Licences and sources of the Ubuntu libraries inside the AppImage
// (REVIEW-phase5 H1, run by .github/workflows/release.yml on Ubuntu 22.04).
//
// `tauri build --bundles appimage` (linuxdeploy and its GTK plugin) copies GTK,
// WebKitGTK, GLib and many other libraries of the build machine into the
// AppImage. Most are LGPL or GPL: whoever distributes them must give their
// licence texts and their corresponding source (LGPL-2.1 §6, GPL-2.0 §3,
// GPL-3.0 §6). The .deb, the NSIS installer and the APK bundle none of them.
//
//   node scripts/appimage-licenses.mjs runtime-pin
//     scripts/appimage-runtime.json is complete (release.yml `check`).
//   node scripts/appimage-licenses.mjs runtime-fetch <dir>
//     Downloads the pinned AppImage runtime and the exact source of it and of
//     every library linked into it (libfuse…), checks their sha256 and takes
//     each licence text out of its archive.
//   node scripts/appimage-licenses.mjs runtime-replace <appimage> <runtime>
//     Puts the pinned runtime in front of the AppImage's file system, in
//     place of the one linuxdeploy added.
//   node scripts/appimage-licenses.mjs notices <appdir> <outdir> <version> <runtime-dir>
//     <appdir> is the extracted AppImage (`--appimage-extract`). Maps every
//     file to the Ubuntu package that installed it (dpkg database) and writes
//     into <outdir>:
//       LICENSES.txt   notices (Spanish): where the sources are, which package
//                      each file comes from, the copyright file of every
//                      package and the full licence texts they cite
//       sources.tsv    `source<TAB>version` of every Ubuntu source package
//       files.tsv      `file<TAB>origin` of every file (`check` compares it)
//       tauri.json     config that puts LICENSES.txt inside the AppImage
//     Fails on a file that neither is opendocx's nor comes from a package.
//   node scripts/appimage-licenses.mjs check <appdir> <outdir>
//     The rebuilt AppImage holds LICENSES.txt and exactly the same files.
//   node scripts/appimage-licenses.mjs sources <dir> <outdir>
//     <dir> holds the .dsc of every source package in sources.tsv.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdirSync, openSync, readdirSync, readFileSync, readSync, writeFileSync } from "node:fs";
import { join, posix, resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const PRODUCT = "opendocx";
/** The pinned AppImage runtime and its sources (filled by hand, see its comment). */
export const PIN_FILE = "scripts/appimage-runtime.json";
/** File name of the pinned runtime in the runtime folder. */
export const RUNTIME = "runtime-x86_64";
/** Where the notices go inside the AppImage (tauri.json). */
export const INSIDE = `usr/share/doc/${PRODUCT}/APPIMAGE-LICENSES.txt`;
/** Licence texts always shipped: those of the LGPL/GPL libraries. */
const ALWAYS = ["GPL-2", "GPL-3", "LGPL-2", "LGPL-2.1", "LGPL-3"];
/** Caches that the build tools generate from the packages' data. */
const GENERATED = new Set(["gschemas.compiled", "loaders.cache", "immodules.cache", "giomodule.cache", "icon-theme.cache"]);

/** Places of the build machine (Ubuntu); tests pass their own. */
export const SYSTEM = {
  infoDir: "/var/lib/dpkg/info",
  docDir: "/usr/share/doc",
  licensesDir: "/usr/share/common-licenses",
  arch: "amd64",
  osRelease: "/etc/os-release",
  query: (packages) => {
    const format = "-f=${Package}\\t${Architecture}\\t${Version}\\t${Source}\\t${Status}\\n";
    try {
      return execFileSync("dpkg-query", ["-W", format, "--", ...packages], { encoding: "utf8", maxBuffer: 64 << 20 });
    } catch (error) {
      // Exit 1 when one is not installed: the others are still printed.
      return String(error.stdout ?? "");
    }
  },
};

/** `rel` (posix, relative to the AppDir) belongs to opendocx or to the packaging tools, if it does. */
export function ownOrigin(rel) {
  const p = PRODUCT;
  if (
    rel === `usr/bin/${p}` ||
    rel.startsWith(`usr/lib/${p}/`) || // resources (LICENSE, THIRD_PARTY_NOTICES.txt…)
    rel.startsWith(`usr/share/doc/${p}/`) ||
    rel === `usr/share/applications/${p}.desktop` ||
    new RegExp(`^usr/share/icons/hicolor/[^/]+/apps/${p}\\.(png|svg)$`).test(rel) ||
    new RegExp(`^(\\.DirIcon|${p}\\.(desktop|png|svg))$`).test(rel)
  ) {
    return "opendocx";
  }
  // AppRun (AppImageKit, MIT) and the hooks of linuxdeploy's plugins (MIT).
  if (rel === "AppRun" || rel === "AppRun.wrapped" || rel.startsWith("apprun-hooks/")) return "tool";
  if (GENERATED.has(posix.basename(rel))) return "generated";
  return null;
}

/** Every regular file under `dir`, as posix paths relative to it (symbolic links are left out). */
export function listFiles(dir) {
  const out = [];
  const walk = (rel) => {
    for (const entry of readdirSync(join(dir, rel), { withFileTypes: true })) {
      const child = rel ? `${rel}/${entry.name}` : entry.name;
      if (entry.isDirectory()) walk(child);
      else if (entry.isFile()) out.push(child);
    }
  };
  walk("");
  return out.sort();
}

function isElf(path) {
  const fd = openSync(path, "r");
  try {
    const head = Buffer.alloc(4);
    return readSync(fd, head, 0, 4, 0) === 4 && head.equals(Buffer.from([0x7f, 0x45, 0x4c, 0x46]));
  } finally {
    closeSync(fd);
  }
}

/** Which installed package owns each path: read from the dpkg database (`*.list`). */
export function readOwners(infoDir) {
  const byPath = new Map();
  const byName = new Map();
  for (const file of readdirSync(infoDir)) {
    if (!file.endsWith(".list")) continue;
    const pkg = file.slice(0, -".list".length);
    for (const path of readFileSync(join(infoDir, file), "utf8").split("\n")) {
      if (!path.startsWith("/") || path === "/.") continue;
      const owners = byPath.get(path) ?? [];
      owners.push(pkg);
      byPath.set(path, owners);
      const name = posix.basename(path);
      const same = byName.get(name) ?? [];
      same.push(path);
      byName.set(name, same);
    }
  }
  return { byPath, byName };
}

/** `/usr/lib/…` and `/lib/…` are the same folder on Ubuntu (merged /usr). */
function variants(path) {
  const out = [path];
  for (const [a, b] of [["/usr/lib/", "/lib/"], ["/usr/bin/", "/bin/"], ["/usr/sbin/", "/sbin/"]]) {
    if (path.startsWith(a)) out.push(b + path.slice(a.length));
    else if (path.startsWith(b)) out.push(a + path.slice(b.length));
  }
  return out;
}

/** Packages of another architecture (`:i386`) never provide the AppImage's files. */
const otherArch = (pkg, arch) => pkg.includes(":") && !pkg.endsWith(`:${arch}`);

/**
 * The package that installed the file `rel` of the AppDir: the same path, or
 * (linuxdeploy puts libraries in usr/lib/) the longest matching end of a path
 * owned by one package. Returns `{ pkg, path }` or `{ candidates }`.
 */
export function findOwner(rel, elf, owners, arch = "amd64") {
  for (const path of variants(`/${rel}`)) {
    const pkgs = (owners.byPath.get(path) ?? []).filter((p) => !otherArch(p, arch));
    if (pkgs.length === 1) return { pkg: pkgs[0], path };
  }
  const parts = rel.split("/");
  let best = 0;
  let found = [];
  for (const path of owners.byName.get(parts[parts.length - 1]) ?? []) {
    const other = path.split("/");
    let same = 0;
    while (same < parts.length && same < other.length - 1 && parts[parts.length - 1 - same] === other[other.length - 1 - same]) same++;
    const pkgs = (owners.byPath.get(path) ?? []).filter((p) => !otherArch(p, arch));
    if (pkgs.length === 0 || same < best) continue;
    if (same > best) found = [];
    best = same;
    for (const pkg of pkgs) found.push({ pkg, path });
  }
  // A library may match by name alone; any other file needs its folder too.
  const distinct = [...new Set(found.map((f) => f.pkg))];
  if (best >= (elf ? 1 : 2) && distinct.length === 1) return found[0];
  return { candidates: found.map((f) => `${f.path} (${f.pkg})`) };
}

/** `name (version)` of the dpkg Source field; empty means the binary package itself. */
export function parseSource(pkg, version, source) {
  const m = /^\s*([^\s(]+)(?:\s*\(([^)]+)\))?\s*$/.exec(source ?? "");
  if (!m) return { name: pkg, version };
  return { name: m[1], version: m[2] ?? version };
}

/** Name of a package without its architecture (`libglib2.0-0:amd64` → `libglib2.0-0`). */
const plain = (pkg) => pkg.split(":")[0];

function packageInfo(pkgs, sys) {
  const info = new Map();
  if (pkgs.length === 0) return info;
  for (const line of sys.query(pkgs).split("\n")) {
    const [name, arch, version, source, status] = line.split("\t");
    if (!name || !version || !/installed$/.test(status ?? "")) continue;
    const key = arch === "all" || !arch ? name : `${name}:${arch}`;
    info.set(name, { version, source: parseSource(name, version, source) });
    info.set(key, info.get(name));
  }
  return info;
}

/** The text of a file of the system, or null. */
function readText(path) {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
}

const pad = (text, width) => (text.length >= width ? `${text} ` : text.padEnd(width));
const rule = (title, char = "=") => `${title}\n${char.repeat(Math.min(title.length, 78))}\n`;

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** What is missing or wrong in the runtime pin (empty when it can be used). */
export function pinProblems(pin) {
  const problems = [];
  const hex = /^[0-9a-f]{64}$/;
  const https = /^https:\/\/\S+$/;
  if (!https.test(pin?.runtime?.url ?? "")) problems.push("runtime.url: dirección https del runtime fijado");
  if (!hex.test(pin?.runtime?.sha256 ?? "")) problems.push("runtime.sha256");
  const sources = Array.isArray(pin?.sources) ? pin.sources : [];
  for (const needed of ["type2-runtime", "libfuse"]) {
    if (!sources.some((s) => s?.name === needed)) problems.push(`sources: falta ${needed}`);
  }
  sources.forEach((s, i) => {
    const at = `sources[${i}] (${s?.name ?? "?"})`;
    for (const key of ["name", "version", "licence", "licenseFile"]) if (!s?.[key]) problems.push(`${at}.${key}`);
    if (!https.test(s?.url ?? "")) problems.push(`${at}.url`);
    if (!hex.test(s?.sha256 ?? "")) problems.push(`${at}.sha256`);
  });
  return problems;
}

/** File name of a pinned source archive (`libfuse-fuse-3.16.2.tar.gz`). */
export function sourceFileName(source) {
  const base = posix.basename(new URL(source.url).pathname);
  return base.startsWith(source.name) ? base : `${source.name}-${base}`;
}

/**
 * Size of the runtime at the start of an AppImage, computed as the runtime
 * does: the end of its ELF section headers or of its last section.
 */
export function runtimeSize(bytes) {
  if (bytes.length < 64 || bytes.readUInt32BE(0) !== 0x7f454c46 || bytes[4] !== 2) {
    throw new Error("no empieza con un ELF de 64 bits");
  }
  const le = bytes[5] === 1;
  const u16 = (at) => (le ? bytes.readUInt16LE(at) : bytes.readUInt16BE(at));
  const u64 = (at) => Number(le ? bytes.readBigUInt64LE(at) : bytes.readBigUInt64BE(at));
  const shoff = u64(0x28);
  const entsize = u16(0x3a);
  const count = u16(0x3c);
  const tableEnd = shoff + entsize * count;
  if (count === 0) return tableEnd;
  const last = shoff + entsize * (count - 1);
  if (last + 0x28 > bytes.length) throw new Error("tabla de secciones fuera del archivo");
  return Math.max(tableEnd, u64(last + 0x18) + u64(last + 0x20)); // sh_offset + sh_size
}

/** `appimage` with its runtime replaced by `runtime`; the file system stays byte for byte. */
export function withRuntime(appimage, runtime) {
  const offset = runtimeSize(appimage);
  if (appimage.subarray(offset, offset + 4).toString("latin1") !== "hsqs") {
    throw new Error("no hay un sistema de archivos squashfs tras el runtime");
  }
  if (runtimeSize(runtime) !== runtime.length) throw new Error("el runtime fijado no acaba donde dice su ELF");
  return Buffer.concat([runtime, appimage.subarray(offset)]);
}

/** Name and code name of the build system (`Ubuntu 22.04.5 LTS`, `jammy`). */
function distro(sys) {
  const text = readText(sys.osRelease) ?? "";
  const field = (key) => new RegExp(`^${key}="?([^"\n]*)"?$`, "m").exec(text)?.[1];
  return { name: field("PRETTY_NAME") ?? "Ubuntu", codename: field("VERSION_CODENAME") ?? "" };
}

/**
 * Maps the AppDir and builds the notices. `sys` gives the dpkg database, the
 * documentation folders and dpkg-query (SYSTEM on the build machine).
 */
export function buildNotices({ appdir, version, sys = SYSTEM, runtime }) {
  // runtime: { pin, licences: { name: text } } of the pinned runtime (`notices` needs it).
  const owners = readOwners(sys.infoDir);
  const files = [];
  const unknown = [];
  for (const rel of listFiles(appdir)) {
    const own = ownOrigin(rel);
    if (own) {
      files.push({ rel, origin: own });
      continue;
    }
    const owner = findOwner(rel, isElf(join(appdir, rel)), owners, sys.arch);
    if (owner.pkg) files.push({ rel, origin: "package", pkg: owner.pkg, path: owner.path });
    else unknown.push(`${rel}${owner.candidates.length ? `: varios paquetes posibles: ${owner.candidates.join(", ")}` : ""}`);
  }

  const pkgs = [...new Set(files.filter((f) => f.pkg).map((f) => f.pkg))].sort();
  const info = packageInfo(pkgs, sys);
  const problems = [...unknown.map((u) => `sin paquete: ${u}`)];
  for (const pkg of pkgs) if (!info.has(pkg)) problems.push(`paquete no instalado: ${pkg}`);

  // Source packages, with the binary packages built from them.
  const sources = new Map();
  for (const pkg of pkgs) {
    const it = info.get(pkg);
    if (!it) continue;
    const key = `${it.source.name}\t${it.source.version}`;
    const entry = sources.get(key) ?? { ...it.source, binaries: new Set() };
    entry.binaries.add(`${plain(pkg)} ${it.version}`);
    sources.set(key, entry);
  }

  // Copyright file of every binary package, each different text once.
  const copyrights = new Map();
  for (const pkg of pkgs) {
    const path = join(sys.docDir, plain(pkg), "copyright");
    const text = readText(path);
    if (text === null) {
      problems.push(`sin archivo de copyright: ${path}`);
      continue;
    }
    const hash = createHash("sha256").update(text).digest("hex");
    const entry = copyrights.get(hash) ?? { text, pkgs: [] };
    entry.pkgs.push(plain(pkg));
    copyrights.set(hash, entry);
  }
  const cited = new Set(ALWAYS);
  for (const { text } of copyrights.values()) {
    for (const m of text.matchAll(/\/usr\/share\/common-licenses\/([A-Za-z0-9._+-]*[A-Za-z0-9+])/g)) cited.add(m[1]);
  }
  const licences = [];
  for (const name of [...cited].sort()) {
    const text = readText(join(sys.licensesDir, name));
    if (text !== null) licences.push({ name, text });
    // The LGPL/GPL texts must be there; another name a copyright file cites
    // wrongly (a file the system does not have) is only reported.
    else if (ALWAYS.includes(name)) problems.push(`sin texto de licencia: ${join(sys.licensesDir, name)}`);
    else console.warn(`Aviso: un archivo de copyright cita ${join(sys.licensesDir, name)}, que no existe.`);
  }

  const os = distro(sys);
  const sourceList = [...sources.values()].sort((a, b) => a.name.localeCompare(b.name));
  const asset = `${PRODUCT}_${version}_amd64.AppImage-sources.tar`;
  let text = rule(`${PRODUCT} ${version}: AppImage para Linux (x86_64). Bibliotecas de Ubuntu incluidas y sus licencias`);
  text += `
Este AppImage lleva, además de ${PRODUCT} (GPL-3.0-or-later; LICENSE y
THIRD_PARTY_NOTICES.txt en usr/lib/${PRODUCT}/), bibliotecas de ${os.name},
el sistema con el que se construyó: GTK, WebKitGTK, GLib y otras. Muchas
tienen licencia LGPL o GPL. Este archivo va dentro del AppImage
(${INSIDE}) y junto a él en la página de la versión.

1. Código fuente
2. Paquetes fuente de Ubuntu incluidos
3. De qué paquete viene cada archivo
4. Copyright de cada paquete
5. Textos de las licencias

`;
  text += rule("1. Código fuente", "-");
  text += `
El código fuente completo de todos los paquetes de la lista 2, en la versión
exacta que lleva este AppImage, está en la misma página de la versión, junto
al AppImage:

  ${asset}

Contiene los archivos .dsc, .orig.tar.* y .debian.tar.* de cada paquete, tal
como los publica Ubuntu. También están en Ubuntu:

  apt-get source PAQUETE=VERSIÓN     (con las fuentes deb-src de ${os.codename || "Ubuntu"})
  https://launchpad.net/ubuntu/+source/PAQUETE/VERSIÓN

Para cambiar una biblioteca LGPL, compílala desde ese código y pon la tuya en
lugar de la del AppImage: extráelo con --appimage-extract y sustituye el
archivo de usr/lib/.

`;
  text += rule(`2. Paquetes fuente de Ubuntu incluidos (${sourceList.length})`, "-");
  text += "\n";
  for (const s of sourceList) {
    text += `${pad(s.name, 28)}${s.version}\n    https://launchpad.net/ubuntu/+source/${s.name}/${s.version}\n`;
    text += `    paquetes: ${[...s.binaries].sort().join(", ")}\n`;
  }
  text += "\n";
  text += rule(`3. De qué paquete viene cada archivo (${files.length})`, "-");
  text += "\n";
  const label = {
    opendocx: `${PRODUCT} (GPL-3.0-or-later)`,
    tool: "herramientas de empaquetado (ver abajo)",
    generated: "generado al empaquetar con los datos de los paquetes de la lista",
  };
  for (const f of files) {
    const it = f.pkg && info.get(f.pkg);
    const origin = f.pkg ? `${plain(f.pkg)} ${it?.version ?? "?"} (${f.path})` : label[f.origin];
    text += `${f.rel}\n    ${origin}\n`;
  }
  text += `
Herramientas de empaquetado (licencia MIT, texto en la sección 5):
- AppRun: AppImageKit, https://github.com/AppImage/AppImageKit
- apprun-hooks/: linuxdeploy y sus plugins, https://github.com/linuxdeploy
`;
  if (runtime) {
    const { pin, licences: texts } = runtime;
    text += `
Arranque del AppImage (runtime): son los primeros bytes del archivo, antes de
este sistema de archivos. Es el runtime de AppImage fijado en
scripts/${posix.basename(PIN_FILE)} (sha256 ${pin.runtime.sha256},
${pin.runtime.url}). Lleva enlazadas dentro estas bibliotecas; el código
fuente exacto de todas está en ${asset}, carpeta appimage-runtime/:
`;
    for (const s of pin.sources) text += `  ${pad(`${s.name} ${s.version}`, 28)}${s.licence}, ${sourceFileName(s)}\n`;
    text += `
Para cambiar libfuse u otra de ellas, compila el runtime con ese código y pon
el tuyo en lugar de los primeros bytes del AppImage (los que indica
--appimage-offset): el sistema de archivos que sigue no cambia.
`;
    for (const s of pin.sources) {
      if (!texts?.[s.name]) problems.push(`sin texto de licencia del runtime: ${s.name}`);
    }
  } else {
    problems.push("falta el runtime fijado del AppImage");
  }
  text += "\n";
  text += rule("4. Copyright de cada paquete", "-");
  for (const { text: copyright, pkgs: names } of copyrights.values()) {
    text += `\n=== ${names.join(", ")}: /usr/share/doc/<paquete>/copyright ===\n\n${copyright.trimEnd()}\n`;
  }
  text += "\n";
  text += rule("5. Textos de las licencias", "-");
  for (const l of licences) text += `\n=== ${l.name} (${join(sys.licensesDir, l.name)}) ===\n\n${l.text.trimEnd()}\n`;
  text += `\n=== MIT (AppRun, linuxdeploy) ===\n\n${MIT}\n`;
  for (const s of runtime?.pin.sources ?? []) {
    const licence = runtime?.licences?.[s.name];
    if (licence) text += `\n=== ${s.name} ${s.version} (runtime): ${s.licenseFile} ===\n\n${licence.trimEnd()}\n`;
  }

  return {
    text,
    problems,
    sources: sourceList.map((s) => `${s.name}\t${s.version}\n`).join(""),
    files: files.map((f) => `${f.rel}\t${f.pkg ? plain(f.pkg) : f.origin}\n`).join(""),
  };
}

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

/** What `check` finds wrong in the rebuilt AppDir (empty when it is fine). */
export function checkRebuilt({ appdir, outdir, sys = SYSTEM }) {
  const notices = readFileSync(join(outdir, "LICENSES.txt"));
  const inside = listFiles(appdir).filter((rel) => rel.endsWith(posix.basename(INSIDE)));
  const problems = [];
  if (!inside.some((rel) => readFileSync(join(appdir, rel)).equals(notices))) {
    problems.push(`el AppImage no lleva ${INSIDE} (o no es el generado)`);
  }
  const { files, problems: found } = buildNotices({ appdir, version: "", sys });
  problems.push(...found.filter((p) => !p.includes("runtime")));
  const wanted = new Set(readFileSync(join(outdir, "files.tsv"), "utf8").split("\n").filter(Boolean));
  const now = new Set(files.split("\n").filter((line) => line && !inside.some((rel) => line.startsWith(`${rel}\t`))));
  for (const line of now) if (!wanted.has(line)) problems.push(`archivo nuevo: ${line}`);
  for (const line of wanted) if (!now.has(line)) problems.push(`falta: ${line}`);
  return problems;
}

/** Source packages of sources.tsv without their .dsc in `dir`. */
export function missingSources(dir, sourcesTsv) {
  const present = new Set(readdirSync(dir));
  return sourcesTsv
    .split("\n")
    .filter(Boolean)
    .map((line) => line.split("\t"))
    .filter(([name, version]) => !present.has(`${name}_${(version ?? "").replace(/^\d+:/, "")}.dsc`))
    .map(([name, version]) => `${name} ${version}`);
}

function readPin() {
  return JSON.parse(readFileSync(new URL(`../${PIN_FILE}`, import.meta.url), "utf8"));
}

/** The pinned runtime and its licence texts, from the folder of `runtime-fetch`. */
function readRuntime(dir, pin) {
  const licences = {};
  for (const s of pin.sources) {
    const text = readText(join(dir, `${s.name}.LICENSE.txt`));
    if (text) licences[s.name] = text;
  }
  if (sha256(readFileSync(join(dir, RUNTIME))) !== pin.runtime.sha256) throw new Error(`${RUNTIME} no es el fijado`);
  return { pin, licences };
}

/** Downloads `url` and checks its sha256. */
async function download(url, expected) {
  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const actual = sha256(bytes);
  if (actual !== expected) throw new Error(`${url}: sha256 ${actual}, se esperaba ${expected}`);
  return bytes;
}

async function fetchRuntime(dir, pin) {
  mkdirSync(join(dir, "appimage-runtime"), { recursive: true });
  writeFileSync(join(dir, RUNTIME), await download(pin.runtime.url, pin.runtime.sha256), { mode: 0o755 });
  for (const s of pin.sources) {
    const file = join(dir, "appimage-runtime", sourceFileName(s));
    writeFileSync(file, await download(s.url, s.sha256));
    // GNU tar finds the compression by itself; the archive has one top folder.
    const text = execFileSync("tar", ["-xOf", file, "--wildcards", "--no-wildcards-match-slash", `*/${s.licenseFile}`], {
      maxBuffer: 16 << 20,
    });
    if (text.length === 0) throw new Error(`${sourceFileName(s)}: no lleva ${s.licenseFile}`);
    writeFileSync(join(dir, `${s.name}.LICENSE.txt`), text);
    writeFileSync(join(dir, "appimage-runtime", `${s.name}.LICENSE.txt`), text);
  }
}

function fail(problems) {
  console.error(problems.map((p) => `  ${p}`).join("\n"));
  process.exit(1);
}

async function main(argv) {
  const [command, ...args] = argv;
  if (command === "runtime-pin") {
    const problems = pinProblems(readPin());
    if (problems.length > 0) {
      console.error(`${PIN_FILE} está incompleto: el AppImage no se puede publicar sin su runtime fijado.`);
      fail(problems);
    }
    console.log("AppImage: runtime fijado.");
  } else if (command === "runtime-fetch") {
    const [dir] = args;
    const pin = readPin();
    const problems = pinProblems(pin);
    if (!dir || problems.length > 0) fail(problems.length > 0 ? problems : ["uso: runtime-fetch <carpeta>"]);
    await fetchRuntime(dir, pin);
    console.log(`AppImage: runtime fijado y ${pin.sources.length} fuentes descargados y comprobados.`);
  } else if (command === "runtime-replace") {
    const [appimage, runtime] = args;
    if (!appimage || !runtime) fail(["uso: runtime-replace <appimage> <runtime>"]);
    writeFileSync(appimage, withRuntime(readFileSync(appimage), readFileSync(runtime)), { mode: 0o755 });
    console.log(`AppImage: runtime fijado puesto (${readFileSync(runtime).length} bytes).`);
  } else if (command === "notices") {
    const [appdir, outdir, version, runtimeDir] = args;
    if (!appdir || !outdir || !version || !runtimeDir) fail(["uso: notices <appdir> <outdir> <versión> <carpeta del runtime>"]);
    const runtime = readRuntime(runtimeDir, readPin());
    const notices = buildNotices({ appdir, version, runtime });
    if (notices.problems.length > 0) {
      console.error(`Archivos del AppImage sin licencia conocida (${notices.problems.length}):`);
      fail(notices.problems);
    }
    mkdirSync(outdir, { recursive: true });
    const licenses = resolve(outdir, "LICENSES.txt");
    writeFileSync(licenses, notices.text);
    writeFileSync(join(outdir, "sources.tsv"), notices.sources);
    writeFileSync(join(outdir, "files.tsv"), notices.files);
    const config = { bundle: { linux: { appimage: { files: { [INSIDE]: licenses } } } } };
    writeFileSync(join(outdir, "tauri.json"), `${JSON.stringify(config, null, 2)}\n`);
    const count = notices.sources.split("\n").filter(Boolean).length;
    console.log(`AppImage: ${notices.files.split("\n").filter(Boolean).length} archivos, ${count} paquetes fuente de Ubuntu.`);
  } else if (command === "check") {
    const [appdir, outdir] = args;
    const problems = checkRebuilt({ appdir, outdir });
    if (problems.length > 0) {
      console.error("El AppImage reconstruido no coincide con sus avisos de licencia:");
      fail(problems);
    }
    console.log("AppImage: lleva sus avisos de licencia y los mismos archivos.");
  } else if (command === "sources") {
    const [dir, outdir] = args;
    const missing = missingSources(dir, readFileSync(join(outdir, "sources.tsv"), "utf8"));
    if (missing.length > 0) {
      console.error("Falta el código fuente de:");
      fail(missing);
    }
    console.log(`AppImage: código fuente de ${readdirSync(dir).filter((f) => f.endsWith(".dsc")).length} paquetes.`);
  } else {
    fail([`orden desconocida: ${command ?? ""} (runtime-pin, runtime-fetch, runtime-replace, notices, check o sources)`]);
  }
}

// Run only when executed directly.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv.slice(2)).catch((error) => fail([String(error?.message ?? error)]));
}
