// @vitest-environment node
// scripts/vite-licenses.mjs: `pnpm build` fails when bundled npm code has no
// licence text in THIRD_PARTY_NOTICES.txt (task 5.8b).
import { describe, expect, it } from "vitest";
import { listedPackages, packageOf } from "../../scripts/vite-licenses.mjs";

describe("licence guard of the web bundle", () => {
  it("names the npm package of each bundled module", () => {
    const store = "/repo/node_modules/.pnpm";
    expect(packageOf(`${store}/clsx@2.1.1/node_modules/clsx/dist/clsx.mjs`)).toBe("clsx");
    expect(packageOf(`${store}/@tiptap+core@3.35.2/node_modules/@tiptap/core/dist/index.js`)).toBe("@tiptap/core");
    expect(packageOf("C:\\repo\\node_modules\\svelte\\src\\index.js")).toBe("svelte");
    expect(packageOf("\0vite/preload-helper.js")).toBe("vite");
    expect(packageOf("\0rolldown/runtime.js")).toBe("rolldown");
    expect(packageOf("/repo/src/app/App.svelte")).toBeNull();
    expect(packageOf("/repo/LICENSE?raw")).toBeNull();
  });

  it("reads the npm packages listed in the notices", () => {
    const notices = "Contents\nnpm: svelte 5.60.2 (MIT)\nnpm: @tauri-apps/api 2.9.0 (Apache-2.0 OR MIT)\ncrate: tauri 2.13.0 (MIT)\n";
    expect([...listedPackages(notices)].sort()).toEqual(["@tauri-apps/api", "svelte"]);
  });
});
