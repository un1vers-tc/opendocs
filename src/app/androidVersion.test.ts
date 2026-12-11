import { describe, expect, it } from "vitest";
import { readVersions, versionCode, versionProblems } from "../../scripts/android-version.mjs";

describe("Android versionCode", () => {
  it("follows the version and always grows", () => {
    expect(versionCode("0.1.0")).toBe(1_000);
    expect(versionCode("1.2.3")).toBe(1_002_003);
    expect(versionCode("0.9.999")).toBeLessThan(versionCode("0.10.0"));
    expect(versionCode("1.999.999")).toBeLessThan(versionCode("2.0.0"));
    expect(() => versionCode("1.0.0-beta.1")).toThrow();
    expect(() => versionCode("1.1000.0")).toThrow();
  });

  it("refuses a release that would not install over the previous one", () => {
    const same = { tauri: "0.2.0", npm: "0.2.0", cargo: "0.2.0", pinnedCode: undefined };
    expect(versionProblems(same, "0.1.9")).toEqual([]);
    expect(versionProblems(same, "0.2.0")).toHaveLength(1);
    expect(versionProblems({ ...same, npm: "0.1.0" })).toHaveLength(1);
    expect(versionProblems({ ...same, pinnedCode: 7 })).toHaveLength(1);
  });

  it("the repository versions agree and give a valid code", () => {
    const versions = readVersions(process.cwd());
    expect(versionProblems(versions)).toEqual([]);
  });
});
