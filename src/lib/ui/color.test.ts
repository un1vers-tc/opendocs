import { afterEach, describe, expect, it } from "vitest";
import { COLORS, getColor, initColor, setColor } from "./color.svelte";

describe("app colour", () => {
  afterEach(() => {
    localStorage.clear();
    initColor();
  });

  it("is purple until another one is chosen, and is kept on this device", () => {
    initColor();
    expect(getColor()).toBe("morado");
    setColor("azul");
    expect(document.documentElement.dataset.color).toBe("azul");
    initColor();
    expect(getColor()).toBe("azul");
  });

  it("ignores a saved colour that no longer exists", () => {
    localStorage.setItem("opendocx.color", "fucsia");
    initColor();
    expect(COLORS).toContain(getColor());
    expect(document.documentElement.dataset.color).toBe("morado");
  });
});
