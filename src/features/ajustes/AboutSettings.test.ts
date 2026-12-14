import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import AboutSettings from "./AboutSettings.svelte";
import { licenseSections, shortTitle } from "./licenseTexts";

const t = es.ajustes;
const AXE = { rules: { "color-contrast": { enabled: false }, region: { enabled: false } } };

describe("bundled licence texts (5.8b)", () => {
  it("cover the fonts, the dictionary, the Android libraries, the npm runtime and the app's crates", () => {
    const sections = licenseSections(
      readFileSync("src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt", "utf8"),
    );
    const titles = sections.map((s) => s.title);
    expect(titles[0]).toMatch(/^Contents \(\d+ components\)$/);
    for (const start of ["Liberation", "Spanish spell-check dictionary", "Android libraries", "Apache License 2.0"]) {
      expect(titles.some((title) => title.startsWith(start))).toBe(true);
    }
    const contents = sections[0]?.text ?? "";
    for (const name of ["svelte", "@tauri-apps/api", "dompurify", "docx"]) {
      expect(contents).toMatch(new RegExp(`^npm: ${name} `, "m"));
    }
    for (const name of ["tauri", "typst", "rusqlite", "snow"]) {
      expect(contents).toMatch(new RegExp(`^crate: ${name} `, "m"));
    }
    // Build and test tools are not shipped.
    expect(contents).not.toMatch(/^npm: vitest /m);
    expect(sections.every((s) => s.text.trim().length > 0)).toBe(true);
  });

  it("shortens long package lists", () => {
    expect(shortTitle("a 1, b 2, c 3, d 4")).toEqual({ shown: "a 1, b 2, c 3, d 4", more: 0 });
    expect(shortTitle("a 1, b 2, c 3, d 4, e 5")).toEqual({ shown: "a 1, b 2, c 3", more: 2 });
  });
});

describe("Acerca de", () => {
  it("opens the GPL text offline in an accessible dialog", async () => {
    render(AboutSettings);
    expect(screen.getByText(new RegExp(t.copyright))).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.viewLicense }));
    const dialog = await screen.findByRole("dialog", { name: t.licenseTitle });
    const region = await within(dialog).findByRole("region", { name: t.licenseTextLabel });
    expect(region.tabIndex).toBe(0);
    const text = region.querySelector("pre");
    expect(text?.lang).toBe("en");
    expect(text?.textContent).toContain("GNU GENERAL PUBLIC LICENSE");
    expect(text?.textContent).toContain("Version 3, 29 June 2007");
    expect((await axe.run(dialog, AXE)).violations.map((v) => v.id)).toEqual([]);
  });

  it("lists the third-party notices and draws a block's text only when it is opened", async () => {
    render(AboutSettings);
    await fireEvent.click(screen.getByRole("button", { name: t.viewThirdParty }));
    const dialog = await screen.findByRole("dialog", { name: t.thirdPartyTitle });
    const list = await within(dialog).findByRole("region", { name: t.thirdPartyListLabel });
    const blocks = [...list.querySelectorAll("details")];
    expect(blocks.length).toBeGreaterThan(100);
    expect(list.querySelector("pre")).toBeNull();

    const fonts = blocks.find((d) => d.querySelector("summary")?.textContent?.startsWith("Liberation"));
    expect(fonts).toBeTruthy();
    fonts!.open = true;
    await fireEvent(fonts!, new Event("toggle"));
    await waitFor(() => expect(fonts!.querySelector("pre")?.textContent).toContain("SIL OPEN FONT LICENSE"));
    expect(fonts!.querySelector("pre")?.lang).toBe("en");
    expect(list.querySelectorAll("pre")).toHaveLength(1);

    // A text shared by many packages: short summary, full list inside.
    const shared = blocks.find((d) => d.querySelector("summary")?.textContent?.includes("más"));
    expect(shared).toBeTruthy();
    shared!.open = true;
    await fireEvent(shared!, new Event("toggle"));
    await waitFor(() => expect(shared!.querySelector(".names")).toBeTruthy());
    expect((await axe.run(dialog, AXE)).violations.map((v) => v.id)).toEqual([]);
  });
});
