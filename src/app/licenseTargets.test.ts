// @vitest-environment node
// scripts/licenses.mjs gates the crates built for SHIPPED_TARGETS and
// BUILT_TARGETS only (PLAN §0.12 (b), REVIEW-phase5 L9): those lists must
// name every target the workflows build for.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { BUILT_TARGETS, SHIPPED_TARGETS, workflowTargets } from "../../scripts/licenses.mjs";

const WORKFLOWS = join(__dirname, "../../.github/workflows");
const read = (name: string) => readFileSync(join(WORKFLOWS, name), "utf8");

describe("targets of the licence gate", () => {
  it("reads --target, rustup, the toolchain targets and the runner of each build", () => {
    const yaml = [
      "jobs:",
      "  a:",
      "    runs-on: windows-2025",
      "    steps:",
      "      - run: pnpm tauri build --bundles nsis --ci # host build",
      "  b:",
      "    runs-on: ubuntu-24.04",
      "    steps:",
      "      - uses: dtolnay/rust-toolchain@0 # stable",
      "        with:",
      "          targets: aarch64-linux-android, armv7-linux-androideabi",
      "      - run: rustup target add i686-linux-android",
      "      - run: pnpm tauri android build --apk --target x86_64 --ci",
      "      - run: cargo build --target=riscv64gc-unknown-linux-gnu",
    ].join("\n");
    expect([...workflowTargets(yaml)].sort()).toEqual([
      "aarch64-linux-android",
      "armv7-linux-androideabi",
      "i686-linux-android",
      "riscv64gc-unknown-linux-gnu",
      "x86_64-linux-android",
      "x86_64-pc-windows-msvc",
    ]);
    expect([...workflowTargets("    runs-on: ubuntu-22.04\n      - run: pnpm tauri android build --apk")].length).toBe(4);
  });

  it("SHIPPED_TARGETS are exactly the targets of the release", () => {
    const shipped = new Set([...workflowTargets(read("release.yml")), ...workflowTargets(read("android.yml"))]);
    expect([...shipped].sort()).toEqual([...SHIPPED_TARGETS].sort());
  });

  it("BUILT_TARGETS name every target any workflow builds for", () => {
    const files = readdirSync(WORKFLOWS).filter((name) => /\.ya?ml$/.test(name));
    expect(files).toContain("ci.yml");
    for (const name of files) {
      for (const target of workflowTargets(read(name))) {
        expect(BUILT_TARGETS, `${name} builds for ${target}`).toContain(target);
      }
    }
  });
});
