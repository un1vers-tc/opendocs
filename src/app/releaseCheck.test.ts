// @vitest-environment node
// scripts/release-check.mjs, run first by release.yml (task 5.8): a release
// must be newer than every earlier one and keep the ids, so it installs over
// the previous version on Android, Windows and Linux without losing data.
import { describe, expect, it } from "vitest";
import { previousRelease, readRepo, releaseProblems, type Repo } from "../../scripts/release-check.mjs";

function repo(version: string, change: Partial<Repo> = {}): Repo {
  return {
    versions: { tauri: version, npm: version, cargo: version, pinnedCode: undefined },
    tauriConf: { identifier: "es.opendocx.app", productName: "opendocx", bundle: { windows: { nsis: { installMode: "currentUser" } } } },
    androidId: "es.opendocx.app",
    cargoToml: '[dependencies]\ntauri = "2"\n',
    packageJson: '{"dependencies":{"@tauri-apps/api":"^2"}}',
    ...change,
  };
}

describe("release check", () => {
  it("finds the last release among the tags", () => {
    const tags = ["v0.1.0", "v0.10.0", "v0.9.3", "v0.2.0-beta.1", "v1.1000.0", "nightly", ""];
    expect(previousRelease(tags, "v0.11.0")).toBe("0.10.0");
    expect(previousRelease(["v0.2.0"], "v0.2.0")).toBeUndefined(); // a re-run of the same tag
    expect(previousRelease([], "v0.1.0")).toBeUndefined();
  });

  it("accepts a newer version whose tag matches the app version", () => {
    expect(releaseProblems("v0.2.0", ["v0.1.0", "v0.1.5", "v0.2.0"], repo("0.2.0"))).toEqual([]);
    expect(releaseProblems("v0.1.0", [], repo("0.1.0"))).toEqual([]);
  });

  it("refuses a version that is not greater than the last release", () => {
    expect(releaseProblems("v0.2.0", ["v0.2.0", "v0.3.0"], repo("0.2.0")).join()).toMatch(/not higher than 0\.3\.0/);
    expect(releaseProblems("v0.1.9", ["v0.1.10"], repo("0.1.9"))).toHaveLength(1);
  });

  it("refuses bad tags and a tag that differs from the app version", () => {
    expect(releaseProblems("v0.2.0-rc.1", [], repo("0.2.0")).join()).toMatch(/must be vX\.Y\.Z/);
    expect(releaseProblems("v0.2.1", [], repo("0.2.0")).join()).toMatch(/does not match the app version 0\.2\.0/);
    expect(releaseProblems("v0.2.0", [], { ...repo("0.2.0"), versions: { ...repo("0.2.0").versions, npm: "0.1.0" } })).toHaveLength(1);
  });

  it("refuses a release that would install as a different app or update itself", () => {
    const base = repo("0.2.0");
    expect(releaseProblems("v0.2.0", [], { ...base, tauriConf: { ...base.tauriConf, identifier: "es.opendocx" } })).toHaveLength(1);
    expect(releaseProblems("v0.2.0", [], { ...base, tauriConf: { ...base.tauriConf, productName: "OpenDocx" } })).toHaveLength(1);
    expect(releaseProblems("v0.2.0", [], { ...base, androidId: "es.opendocx.app.debug" })).toHaveLength(1);
    const perMachine = { ...base.tauriConf, bundle: { windows: { nsis: { installMode: "perMachine" } } } };
    expect(releaseProblems("v0.2.0", [], { ...base, tauriConf: perMachine })).toHaveLength(1);
    expect(releaseProblems("v0.2.0", [], { ...base, tauriConf: { ...base.tauriConf, plugins: { updater: {} } } })).toHaveLength(1);
    expect(releaseProblems("v0.2.0", [], { ...base, cargoToml: 'tauri-plugin-updater = "2"' })).toHaveLength(1);
  });

  it("the repository passes as the first release of its version", () => {
    const current = readRepo(process.cwd());
    expect(releaseProblems(`v${current.versions.tauri}`, [], current)).toEqual([]);
  });
});
