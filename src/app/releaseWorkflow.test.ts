// @vitest-environment node
// .github/workflows/release.yml: no installer is built unless CI's tests pass
// (REVIEW-phase5 M3), and the AppImage ships the licences and the sources of
// the Ubuntu libraries it carries (H1).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const read = (name: string) => readFileSync(join(__dirname, "../../.github/workflows", name), "utf8");

/** The text of job `name` of a workflow (up to the next job). */
function job(yaml: string, name: string): string {
  const start = yaml.indexOf(`\n  ${name}:\n`);
  expect(start, `job ${name}`).toBeGreaterThan(0);
  const next = yaml.slice(start + 1).search(/\n {2}[\w-]+:\n/);
  return next < 0 ? yaml.slice(start) : yaml.slice(start, start + 1 + next);
}

describe("release workflow", () => {
  const release = read("release.yml");

  it("runs CI's tests before building any installer", () => {
    const ci = read("ci.yml");
    expect(ci).toMatch(/^ {2}workflow_call:/m);
    for (const step of ["pnpm check", "pnpm test", "cargo test --workspace", "pnpm licenses:check"]) {
      expect(ci).toContain(step);
    }
    expect(job(release, "test")).toContain("uses: ./.github/workflows/ci.yml");
    for (const name of ["linux", "windows", "android"]) {
      expect(job(release, name)).toContain("needs: [check, test]");
    }
  });

  it("ships the AppImage with the licences and sources of its Ubuntu libraries", () => {
    const linux = job(release, "linux");
    expect(linux).toContain("--bundles deb,appimage");
    for (const command of ["notices", "check", "sources"]) {
      expect(linux).toMatch(new RegExp(`appimage-licenses\\.mjs"? ${command} `));
    }
    expect(linux).toContain('--config "$RUNNER_TEMP/appimage/tauri.json"');
    expect(linux).toContain('"$out/$appimage-licenses.txt"');
    expect(linux).toContain('"$out/$appimage-sources.tar"');
    expect(job(release, "draft")).toContain('test "$(ls | wc -l)" -eq 6');
  });

  it("puts the pinned runtime in both AppImage builds and ships its sources", () => {
    expect(job(release, "check")).toContain("appimage-licenses.mjs runtime-pin");
    const linux = job(release, "linux");
    expect(linux.indexOf("runtime-fetch")).toBeLessThan(linux.indexOf("--bundles deb,appimage"));
    expect(linux.split("appimage-licenses.mjs runtime-replace").length - 1).toBe(2);
    expect(linux).toContain('cp -r "$RUNNER_TEMP/runtime/appimage-runtime" "$src/"');
  });
});
