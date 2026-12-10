import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Tabs from "./Tabs.svelte";

const tabs = [
  { id: "a", label: "Uno" },
  { id: "b", label: "Dos" },
  { id: "c", label: "Tres" },
];

describe("Tabs", () => {
  it("exposes one tab stop and the selected state", () => {
    render(Tabs, { tabs, selected: "a", label: "Secciones" });
    const all = screen.getAllByRole("tab");
    expect(screen.getByRole("tablist", { name: "Secciones" })).toBeTruthy();
    expect(all.map((t) => t.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
    expect(all.map((t) => t.tabIndex)).toEqual([0, -1, -1]);
    expect(all[0]!.getAttribute("aria-controls")).toBe("panel-a");
  });

  it("moves with the arrow keys, Home and End, and wraps around", async () => {
    render(Tabs, { tabs, selected: "a", label: "Secciones" });
    const [one, two, three] = screen.getAllByRole("tab") as [HTMLElement, HTMLElement, HTMLElement];

    await fireEvent.keyDown(one, { key: "ArrowRight" });
    expect(two.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(two);

    await fireEvent.keyDown(two, { key: "End" });
    expect(three.getAttribute("aria-selected")).toBe("true");

    await fireEvent.keyDown(three, { key: "ArrowRight" });
    expect(one.getAttribute("aria-selected")).toBe("true");

    await fireEvent.keyDown(one, { key: "ArrowLeft" });
    expect(three.getAttribute("aria-selected")).toBe("true");

    await fireEvent.keyDown(three, { key: "Home" });
    expect(one.getAttribute("aria-selected")).toBe("true");
    expect(one.tabIndex).toBe(0);
  });
});
