// @vitest-environment node
// scripts/appimage-licenses.mjs: every file of the AppImage is opendocx's or
// comes from a known Ubuntu package, whose licences and source are shipped
// (REVIEW-phase5 H1). The dpkg database here is invented.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  buildNotices,
  checkRebuilt,
  findOwner,
  INSIDE,
  missingSources,
  parseSource,
  PIN_FILE,
  pinProblems,
  readOwners,
  runtimeSize,
  sourceFileName,
  withRuntime,
  type Pin,
  type System,
} from "../../scripts/appimage-licenses.mjs";

const root = mkdtempSync(join(tmpdir(), "opendocx-appimage-"));
const ELF = Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0]);

/** A complete runtime pin (invented hashes) and the licence texts taken from its sources. */
const HASH = "a".repeat(64);
const PIN: Pin = {
  runtime: { url: "https://example.org/type2-runtime/runtime-x86_64", sha256: HASH },
  sources: [
    { name: "type2-runtime", version: "abc1234", licence: "MIT", licenseFile: "LICENSE", url: "https://example.org/archive/abc1234.tar.gz", sha256: HASH },
    { name: "libfuse", version: "3.16.2", licence: "LGPL-2.1-only", licenseFile: "LGPL2.txt", url: "https://example.org/fuse-3.16.2.tar.gz", sha256: HASH },
  ],
};
const RUNTIME = { pin: PIN, licences: { "type2-runtime": "MIT text of type2-runtime", libfuse: "LGPL text of libfuse" } };

/** A 64-bit little-endian ELF of `length` bytes whose last section ends at `lastEnd`. */
function elf(length: number, lastEnd: number): Buffer {
  const bytes = Buffer.alloc(length);
  bytes.set([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1]);
  bytes.writeBigUInt64LE(64n, 0x28); // e_shoff
  bytes.writeUInt16LE(64, 0x3a); // e_shentsize
  bytes.writeUInt16LE(2, 0x3c); // e_shnum: headers end at 192
  bytes.writeBigUInt64LE(BigInt(lastEnd - 10), 128 + 0x18); // sh_offset of the last one
  bytes.writeBigUInt64LE(10n, 128 + 0x20); // sh_size
  return bytes;
}

function put(path: string, content: string | Buffer): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content);
}

/** A build machine with GTK and GLib installed (64-bit GLib, and a 32-bit one). */
function machine(): System {
  const sys = join(root, "system");
  const list = (pkg: string, paths: string[]) => put(join(sys, "info", `${pkg}.list`), ["/.", ...paths].join("\n") + "\n");
  list("libgtk-3-0:amd64", ["/usr/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu/libgtk-3.so.0", "/usr/lib/x86_64-linux-gnu/libgtk-3.so.0.2404.29"]);
  list("libgtk-3-common", ["/usr/share/glib-2.0/schemas/org.gtk.Settings.FileChooser.gschema.xml"]);
  list("libglib2.0-0:amd64", ["/usr/lib/x86_64-linux-gnu/libglib-2.0.so.0"]);
  list("libglib2.0-0:i386", ["/usr/lib/i386-linux-gnu/libglib-2.0.so.0"]);
  list("libother", ["/usr/share/other/index.theme"]);
  put(join(sys, "doc/libgtk-3-0/copyright"), "GTK\nOn Debian systems: /usr/share/common-licenses/LGPL-2.1.\n");
  put(join(sys, "doc/libgtk-3-common/copyright"), "GTK\nOn Debian systems: /usr/share/common-licenses/LGPL-2.1.\n");
  put(join(sys, "doc/libglib2.0-0/copyright"), "GLib\nSee /usr/share/common-licenses/LGPL-2.1 and /usr/share/common-licenses/MPL-2.0.\n");
  for (const name of ["GPL-2", "GPL-3", "LGPL-2", "LGPL-2.1", "LGPL-3", "MPL-2.0"]) {
    put(join(sys, "licenses", name), `Text of ${name}\n`);
  }
  put(join(sys, "os-release"), 'PRETTY_NAME="Ubuntu 22.04.5 LTS"\nVERSION_CODENAME=jammy\n');
  const installed: Record<string, string> = {
    "libgtk-3-0": "libgtk-3-0\tamd64\t3.24.33-1ubuntu2.2\tgtk+3.0\tinstall ok installed",
    "libgtk-3-common": "libgtk-3-common\tall\t3.24.33-1ubuntu2.2\tgtk+3.0\tinstall ok installed",
    "libglib2.0-0": "libglib2.0-0\tamd64\t2.72.4-0ubuntu2.3\tglib2.0\tinstall ok installed",
  };
  return {
    infoDir: join(sys, "info"),
    docDir: join(sys, "doc"),
    licensesDir: join(sys, "licenses"),
    arch: "amd64",
    osRelease: join(sys, "os-release"),
    query: (packages) => packages.map((p) => installed[p.split(":")[0] ?? ""] ?? "").join("\n"),
  };
}

/** An extracted AppImage as linuxdeploy lays it out. */
function appdir(name: string, extra: Record<string, string | Buffer> = {}): string {
  const dir = join(root, name);
  const files: Record<string, string | Buffer> = {
    AppRun: "#!/bin/sh\n",
    "apprun-hooks/linuxdeploy-plugin-gtk.sh": "export GTK_THEME\n",
    "opendocx.desktop": "[Desktop Entry]\n",
    "usr/bin/opendocx": ELF,
    "usr/lib/opendocx/THIRD_PARTY_NOTICES.txt": "notices\n",
    "usr/share/icons/hicolor/256x256@2/apps/opendocx.png": "png",
    "usr/lib/libgtk-3.so.0": ELF,
    "usr/lib/libglib-2.0.so.0": ELF,
    "usr/share/glib-2.0/schemas/org.gtk.Settings.FileChooser.gschema.xml": "<schemalist/>",
    "usr/share/glib-2.0/schemas/gschemas.compiled": "GVariant",
    ...extra,
  };
  for (const [rel, content] of Object.entries(files)) put(join(dir, rel), content);
  return dir;
}

afterAll(() => rmSync(root, { recursive: true, force: true }));

describe("AppImage licences", () => {
  const sys = machine();

  it("finds the package of each library, also when linuxdeploy moved it to usr/lib", () => {
    const owners = readOwners(sys.infoDir);
    expect(findOwner("usr/lib/libgtk-3.so.0", true, owners)).toEqual({
      pkg: "libgtk-3-0:amd64",
      path: "/usr/lib/x86_64-linux-gnu/libgtk-3.so.0",
    });
    // The 32-bit package never provides a file of the 64-bit AppImage.
    expect(findOwner("usr/lib/libglib-2.0.so.0", true, owners).pkg).toBe("libglib2.0-0:amd64");
    // A data file needs its folder to match, not only its name.
    expect(findOwner("usr/share/index.theme", false, owners).pkg).toBeUndefined();
    expect(parseSource("libgtk-3-0", "3.24.33-1ubuntu2.2", "gtk+3.0")).toEqual({ name: "gtk+3.0", version: "3.24.33-1ubuntu2.2" });
    expect(parseSource("libfoo1", "1.0-1build1", "foo (1.0-1)")).toEqual({ name: "foo", version: "1.0-1" });
    expect(parseSource("zlib1g", "1:1.2.11", "")).toEqual({ name: "zlib1g", version: "1:1.2.11" });
  });

  it("writes the sources, the files and the licence texts", () => {
    const notices = buildNotices({ appdir: appdir("app1"), version: "1.2.3", sys, runtime: RUNTIME });
    expect(notices.problems).toEqual([]);
    expect(notices.sources).toBe("glib2.0\t2.72.4-0ubuntu2.3\ngtk+3.0\t3.24.33-1ubuntu2.2\n");
    expect(notices.files).toContain("usr/lib/libgtk-3.so.0\tlibgtk-3-0\n");
    expect(notices.files).toContain("usr/bin/opendocx\topendocx\n");
    expect(notices.files).toContain("usr/share/glib-2.0/schemas/gschemas.compiled\tgenerated\n");
    const text = notices.text;
    expect(text).toContain("bibliotecas de Ubuntu 22.04.5 LTS");
    expect(text).toContain("opendocx_1.2.3_amd64.AppImage-sources.tar");
    expect(text).toContain("https://launchpad.net/ubuntu/+source/gtk+3.0/3.24.33-1ubuntu2.2");
    expect(text).toContain("=== libgtk-3-0, libgtk-3-common: /usr/share/doc/<paquete>/copyright ===");
    for (const name of ["GPL-2", "GPL-3", "LGPL-2", "LGPL-2.1", "LGPL-3", "MPL-2.0"]) expect(text).toContain(`Text of ${name}`);
    // The pinned runtime: its hash, the source archive of each library linked into it and their licences.
    expect(text).toContain(`sha256 ${HASH}`);
    expect(text).toMatch(/libfuse 3\.16\.2 +LGPL-2\.1-only, libfuse-fuse-3\.16\.2\.tar\.gz/);
    expect(text).toMatch(/type2-runtime abc1234 +MIT, type2-runtime-abc1234\.tar\.gz/);
    expect(text).toContain("LGPL text of libfuse");
  });

  it("needs the pinned runtime and the licence of everything linked into it", () => {
    const app = appdir("app7");
    expect(buildNotices({ appdir: app, version: "1.2.3", sys }).problems).toEqual(["falta el runtime fijado del AppImage"]);
    const noText = { pin: PIN, licences: { "type2-runtime": "MIT" } };
    expect(buildNotices({ appdir: app, version: "1.2.3", sys, runtime: noText }).problems).toEqual([
      "sin texto de licencia del runtime: libfuse",
    ]);
  });

  it("checks the runtime pin", () => {
    expect(pinProblems(PIN)).toEqual([]);
    expect(pinProblems({ ...PIN, sources: PIN.sources.slice(0, 1) })).toEqual(["sources: falta libfuse"]);
    const http = { ...PIN, runtime: { url: "http://example.org/runtime", sha256: "abc" } };
    expect(pinProblems(http)).toEqual(["runtime.url: dirección https del runtime fijado", "runtime.sha256"]);
    // The pin of the repository: the release stops until it is complete.
    const pin = JSON.parse(readFileSync(join(__dirname, "../..", PIN_FILE), "utf8")) as Pin;
    expect(pin.sources.map((source) => source.name)).toEqual(["type2-runtime", "libfuse", "squashfuse", "zstd", "zlib", "musl"]);
    expect(pinProblems(pin).length === 0 || pinProblems(pin).includes("runtime.sha256")).toBe(true);
    expect(sourceFileName({ ...PIN.sources[1]!, url: "https://example.org/releases/libfuse-3.16.2.tar.gz" })).toBe("libfuse-3.16.2.tar.gz");
  });

  it("replaces the runtime in front of the file system, which stays byte for byte", () => {
    expect(runtimeSize(elf(192, 120))).toBe(192); // section headers last
    expect(runtimeSize(elf(300, 300))).toBe(300); // a section last
    const squashfs = Buffer.from("hsqs and the rest of the image");
    const built = Buffer.concat([elf(192, 120), squashfs]);
    const pinned = elf(300, 300);
    pinned.write("pinned", 200);
    const replaced = withRuntime(built, pinned);
    expect(replaced.subarray(0, 300).equals(pinned)).toBe(true);
    expect(replaced.subarray(runtimeSize(replaced)).equals(squashfs)).toBe(true);
    expect(() => withRuntime(Buffer.concat([elf(192, 120), Buffer.from("nope")]), pinned)).toThrow(/squashfs/);
    expect(() => withRuntime(built, Buffer.concat([pinned, Buffer.from("x")]))).toThrow(/runtime fijado/);
    expect(() => runtimeSize(Buffer.from("#!/bin/sh\n"))).toThrow(/ELF/);
  });

  it("refuses a file that comes from no installed package", () => {
    const notices = buildNotices({ appdir: appdir("app2", { "usr/lib/libmystery.so.1": ELF }), version: "1.2.3", sys, runtime: RUNTIME });
    expect(notices.problems).toEqual(["sin paquete: usr/lib/libmystery.so.1"]);
  });

  it("checks that the rebuilt AppImage holds the notices and the same files", () => {
    const out = join(root, "out");
    const first = buildNotices({ appdir: appdir("app3"), version: "1.2.3", sys, runtime: RUNTIME });
    put(join(out, "LICENSES.txt"), first.text);
    put(join(out, "files.tsv"), first.files);
    expect(checkRebuilt({ appdir: appdir("app4", { [INSIDE]: first.text }), outdir: out, sys })).toEqual([]);
    expect(checkRebuilt({ appdir: appdir("app5"), outdir: out, sys })).toEqual([
      `el AppImage no lleva ${INSIDE} (o no es el generado)`,
    ]);
    const changed = checkRebuilt({ appdir: appdir("app6", { [INSIDE]: first.text, "usr/lib/libmystery.so.1": ELF }), outdir: out, sys });
    expect(changed).toContain("sin paquete: usr/lib/libmystery.so.1");

    put(join(root, "src", "glib2.0_2.72.4-0ubuntu2.3.dsc"), "");
    put(join(root, "src", "zlib_1.2.11.dfsg-2.dsc"), "");
    expect(missingSources(join(root, "src"), "glib2.0\t2.72.4-0ubuntu2.3\ngtk+3.0\t3.24.33-1\nzlib\t1:1.2.11.dfsg-2\n")).toEqual([
      "gtk+3.0 3.24.33-1",
    ]);
  });
});
