// @vitest-environment node
// scripts/appimage-licenses.mjs: every file of the AppImage is opendocx's or
// comes from a known Ubuntu package, whose licences and source are shipped
// (REVIEW-phase5 H1). The dpkg database here is invented.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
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
  readOwners,
  type System,
} from "../../scripts/appimage-licenses.mjs";

const root = mkdtempSync(join(tmpdir(), "opendocx-appimage-"));
const ELF = Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0]);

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
    const notices = buildNotices({ appdir: appdir("app1"), version: "1.2.3", sys });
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
  });

  it("refuses a file that comes from no installed package", () => {
    const notices = buildNotices({ appdir: appdir("app2", { "usr/lib/libmystery.so.1": ELF }), version: "1.2.3", sys });
    expect(notices.problems).toEqual(["sin paquete: usr/lib/libmystery.so.1"]);
  });

  it("checks that the rebuilt AppImage holds the notices and the same files", () => {
    const out = join(root, "out");
    const first = buildNotices({ appdir: appdir("app3"), version: "1.2.3", sys });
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
