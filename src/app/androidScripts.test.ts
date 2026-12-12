// @vitest-environment node
// scripts/sign-apk.sh and scripts/check-apk.sh with fake Android build-tools
// (REVIEW-phase3 M6, L2): the CI signing job pins the tools with
// OPENDOCX_BUILD_TOOLS, so a tool planted earlier in PATH must never run.
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import process from "node:process";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

const root = process.cwd();
let dir = "";
let pinned = "";
let decoys = "";
let log = "";

function script(path: string, body: string) {
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}

function run(name: string, args: string[], env: Record<string, string>) {
  return spawnSync("bash", [join(root, "scripts", name), ...args], {
    encoding: "utf8",
    env: { ...process.env, PATH: `${decoys}:${process.env.PATH ?? ""}`, LOG: log, ...env },
  });
}

describe.skipIf(process.platform === "win32")("Android release scripts", () => {
  beforeAll(() => {
    dir = mkdtempSync(join(tmpdir(), "opendocx-apk-"));
    pinned = join(dir, "build-tools", "36.0.0");
    decoys = join(dir, "decoys");
    log = join(dir, "calls.log");
    mkdirSync(pinned, { recursive: true });
    mkdirSync(decoys);
    for (const tool of ["zipalign", "apksigner", "aapt2"]) {
      script(join(decoys, tool), `echo "decoy ${tool}" >> "$LOG"; exit 1`);
    }
    script(join(pinned, "zipalign"), `echo "pinned zipalign" >> "$LOG"; cp "$4" "$5"`);
    script(
      join(pinned, "apksigner"),
      `echo "pinned apksigner $1" >> "$LOG"
case "$1" in
  sign) prev=""; for a in "$@"; do [ "$prev" = "--out" ] && out="$a"; prev="$a"; done; cp "$prev" "$out" ;;
  verify) if [ "$2" = "--print-certs" ]; then echo "Signer #1 certificate SHA-256 digest: ab:cd:ef"; fi ;;
esac`,
    );
    script(
      join(pinned, "aapt2"),
      `case "$2" in
  badging)
    echo "package: name='es.opendocx.app' versionCode='1000' versionName='0.1.0'"
    echo "targetSdkVersion:'36'"
    echo "uses-permission: name='android.permission.INTERNET'"
    if [ -n "$DEBUG_BADGING" ]; then echo application-debuggable; fi ;;
  xmltree)
    echo "A: http://schemas.android.com/apk/res/android:allowBackup(0x01010280)=false"
    echo "A: http://schemas.android.com/apk/res/android:dataExtractionRules(0x01010719)=@0x7f150000"
    if [ -n "$DEBUG_XML" ]; then echo "A: http://schemas.android.com/apk/res/android:debuggable(0x0101000f)=$DEBUG_XML"; fi ;;
esac
exit 0`,
    );
    writeFileSync(join(dir, "app.apk"), "not a real apk");
    writeFileSync(join(dir, "release.jks"), "not a real keystore");
    writeFileSync(join(dir, "keystore.properties"), `storeFile=${join(dir, "release.jks")}\nkeyAlias=opendocx\n`);
  });

  afterAll(() => {
    if (dir) rmSync(dir, { recursive: true, force: true });
  });

  it("signs with the pinned build-tools only, never a tool found in PATH", () => {
    writeFileSync(log, "");
    const out = join(dir, "signed.apk");
    const result = run("sign-apk.sh", [join(dir, "app.apk"), out], {
      OPENDOCX_BUILD_TOOLS: pinned,
      OPENDOCX_KEYSTORE_PROPERTIES: join(dir, "keystore.properties"),
    });
    expect(result.stderr).toBe("");
    expect(result.status).toBe(0);
    expect(existsSync(out)).toBe(true);
    const calls = readFileSync(log, "utf8");
    expect(calls).toContain("pinned zipalign");
    expect(calls).toContain("pinned apksigner sign");
    expect(calls).not.toContain("decoy");
  });

  it("refuses a relative OPENDOCX_BUILD_TOOLS", () => {
    const result = run("sign-apk.sh", [join(dir, "app.apk"), join(dir, "x.apk")], {
      OPENDOCX_BUILD_TOOLS: "build-tools/36.0.0",
      OPENDOCX_KEYSTORE_PROPERTIES: join(dir, "keystore.properties"),
    });
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain("absolute path");
  });

  it("check-apk prints targetSdkVersion and accepts a release APK", () => {
    const ok = run("check-apk.sh", [join(dir, "app.apk"), "1000"], { OPENDOCX_BUILD_TOOLS: pinned });
    expect(ok.stderr).toBe("");
    expect(ok.status).toBe(0);
    expect(ok.stdout).toContain("targetSdkVersion 36");
    const explicitFalse = run("check-apk.sh", [join(dir, "app.apk")], {
      OPENDOCX_BUILD_TOOLS: pinned,
      DEBUG_XML: "false",
    });
    expect(explicitFalse.status).toBe(0);
  });

  it("check-apk fails on a debuggable APK", () => {
    const cases: Record<string, string>[] = [
      { DEBUG_XML: "true" },
      { DEBUG_XML: "(type 0x12)0xffffffff" },
      { DEBUG_BADGING: "1" },
    ];
    for (const env of cases) {
      const result = run("check-apk.sh", [join(dir, "app.apk")], { OPENDOCX_BUILD_TOOLS: pinned, ...env });
      expect(result.status).not.toBe(0);
      expect(result.stderr).toContain("debuggable");
    }
  });
});
