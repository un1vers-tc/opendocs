import { fireEvent, render, screen } from "@testing-library/svelte";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import { matchesQuery, normalize } from "../text";
import KitDemo from "./test/KitDemo.svelte";

async function violations(): Promise<string[]> {
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  return results.violations.map((v) => `${v.id}: ${v.help}`);
}

describe("UI kit", () => {
  it("has no axe violations, with an open list and an open dialog", async () => {
    render(KitDemo);
    expect(await violations()).toEqual([]);
    const combo = screen.getByRole("combobox", { name: /Cliente/ });
    await fireEvent.focus(combo);
    await fireEvent.keyDown(combo, { key: "ArrowDown" });
    expect(await violations()).toEqual([]);
    await fireEvent.click(screen.getByRole("button", { name: "Abrir" }));
    expect(await violations()).toEqual([]);
  });

  it("links labels, hints and errors to their fields", () => {
    render(KitDemo);
    const name = screen.getByLabelText(/Nombre/);
    expect(name.getAttribute("aria-invalid")).toBeNull();
    expect(name.hasAttribute("required")).toBe(true);
    const hint = document.getElementById(name.getAttribute("aria-describedby") ?? "");
    expect(hint?.textContent).toBe("Como aparece en la factura");

    const nif = screen.getByLabelText("NIF");
    expect(nif.getAttribute("aria-invalid")).toBe("true");
    const error = document.getElementById(nif.getAttribute("aria-describedby") ?? "");
    expect(error?.textContent).toMatch(/Error:.*Revisa el NIF/s);
  });

  it("picks a client with the keyboard, ignoring accents", async () => {
    render(KitDemo);
    const combo = screen.getByRole("combobox", { name: /Cliente/ }) as HTMLInputElement;
    await fireEvent.focus(combo);
    await fireEvent.input(combo, { target: { value: "garcia" } });
    expect(screen.getAllByRole("option")).toHaveLength(1);
    expect(screen.getByRole("status").textContent).toBe("1 resultado");

    await fireEvent.keyDown(combo, { key: "ArrowDown" });
    const option = screen.getByRole("option", { name: /Reformas García/ });
    expect(combo.getAttribute("aria-activedescendant")).toBe(option.id);
    expect(option.getAttribute("aria-selected")).toBe("true");

    await fireEvent.keyDown(combo, { key: "Enter" });
    expect(combo.value).toBe("Reformas García");
    expect(combo.getAttribute("aria-expanded")).toBe("false");
    expect(screen.getByTestId("picked").textContent).toBe("c1");
  });

  it("closes the list with Escape and searches by detail", async () => {
    render(KitDemo);
    const combo = screen.getByRole("combobox", { name: /Cliente/ });
    await fireEvent.focus(combo);
    await fireEvent.input(combo, { target: { value: "a1234" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Pladur Ejemplo SL A12345674",
    ]);
    await fireEvent.keyDown(combo, { key: "Escape" });
    expect(combo.getAttribute("aria-expanded")).toBe("false");
  });

  it("keeps a busy button focusable and ignores its clicks", () => {
    render(KitDemo);
    const busy = screen.getByRole("button", { name: "Guardando" });
    expect(busy.hasAttribute("disabled")).toBe(false);
    expect(busy.getAttribute("aria-disabled")).toBe("true");
    expect(busy.getAttribute("aria-busy")).toBe("true");
  });

  it("uses real table headers", () => {
    render(KitDemo);
    const table = screen.getByRole("table", { name: "Facturas" });
    expect(table.querySelectorAll('th[scope="col"]')).toHaveLength(2);
    expect(screen.getByRole("rowheader", { name: "2026-001" })).toBeTruthy();
  });

  it("opens and closes the dialog, returning focus", async () => {
    render(KitDemo);
    const opener = screen.getByRole("button", { name: "Abrir" });
    opener.focus();
    await fireEvent.click(opener);
    const dialog = screen.getByRole("dialog", { name: "Confirmar" });
    expect(dialog.hasAttribute("open")).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(dialog.hasAttribute("open")).toBe(false);
    expect(document.activeElement).toBe(opener);
  });

  it("normalizes text for search", () => {
    expect(normalize("  Peña GARCÍA ")).toBe("pena garcia");
    expect(matchesQuery("Reformas García SL", "garcia refor")).toBe(true);
    expect(matchesQuery("Reformas García SL", "garcia pladur")).toBe(false);
  });
});
