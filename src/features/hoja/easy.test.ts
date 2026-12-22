import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { settled } from "../../lib/api/client";
import { es } from "../../lib/i18n/es";
import { takeWantedDocument } from "../../lib/navigate.svelte";
import { takeUnsaved } from "../editor/unsaved";
import { parseCellName } from "./address";
import { columnTitle, explainFormula, nextToFill, placeName, starters, type Typed } from "./easy";
import { newSheet } from "./ohoja";
import SheetScreen from "./SheetScreen.svelte";

const t = es.hoja.easy;

/** What was typed, from a list of cells by name. */
function typedIn(cells: Record<string, string>): Typed {
  const at = new Map(
    Object.entries(cells).map(([name, raw]) => {
      const { row, col } = parseCellName(name)!;
      return [`${row},${col}`, raw];
    }),
  );
  return (row, col) => at.get(`${row},${col}`) ?? "";
}
const at = (name: string) => parseCellName(name)!;

const expenses = {
  A1: "Concepto",
  B1: "Importe",
  A2: "Placas",
  B2: "45,90",
  A3: "Tornillos",
  B3: "20",
  A4: "Total",
  B4: "=SUMA(B2:B3)",
};

describe("plain words", () => {
  const typed = typedIn(expenses);

  it("calls a cell by its column and its line", () => {
    expect(placeName(typed, at("B3"))).toBe("Importe de Tornillos");
    expect(placeName(typed, at("B4"))).toBe("Total de Importe");
    expect(placeName(typed, at("A3"))).toBe("Concepto, línea 3");
    expect(placeName(typed, at("D9"))).toBe("Línea 9");
    expect(columnTitle(typed, at("B4"))).toBe("Importe");
  });

  it("says what a formula does without showing it", () => {
    expect(explainFormula("=suma(B2:B3)", typed, at("B4"))).toBe("Se calcula solo: es la suma de «Importe».");
    expect(explainFormula("=PROMEDIO(A2:B2)", typed, at("C2"))).toBe(t.functions.PROMEDIO.line);
    expect(explainFormula("=B4/2", typed, at("B6"))).toBe(t.otherFormula);
    const material = typedIn(starters().materials.cells);
    expect(explainFormula(material(1, 3), material, at("D2"))).toBe("Se calcula solo: «Cantidad» por «Precio».");
  });

  it("goes from cell to cell like filling in a form", () => {
    const material = typedIn(starters().materials.cells);
    expect(nextToFill(material, at("A2"), 5)).toEqual(at("B2"));
    // The amount is calculated: from the price, to the next line.
    expect(nextToFill(material, at("C2"), 5)).toEqual(at("A3"));
    // Under the last line there is the total: a new line is needed.
    expect(nextToFill(typed, at("B3"), 5)).toBeNull();
  });
});

describe("easy sheet", () => {
  let calls: [string, Record<string, unknown>][] = [];

  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
    localStorage.clear();
    calls = [];
    mockIPC((command, args) => {
      calls.push([command, args as Record<string, unknown>]);
      switch (command) {
        case "odoc_create":
          return { path: "/datos/Hoja.ohoja", title: "", opened_ms: 1 };
        case "sheet_add_line": // What the core answers for `expenses` (crates/core/src/sheet.rs).
          if (calls.filter(([c]) => c === "sheet_add_line").length > 1) return { row: 3, col: 0, changes: [] };
          return {
            row: 3,
            col: 0,
            changes: [
              { row: 3, col: 0, raw: "", format: "auto" },
              { row: 3, col: 1, raw: "", format: "auto" },
              { row: 4, col: 0, raw: "Total", format: "auto" },
              { row: 4, col: 1, raw: "=SUMA(B2:B4)", format: "auto" },
            ],
          };
        case "sheet_add_up":
          throw { code: "sheet_nothing_to_add" };
        case "document_from_list":
          return { document: { id: "doc-9" }, without_price: 1 };
        default:
          return null;
      }
    });
  });
  afterEach(async () => {
    cleanup();
    await settled();
    takeUnsaved();
    takeWantedDocument();
    localStorage.clear();
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  const cell = (name: string) => {
    const { row, col } = at(name);
    return screen.getByRole("grid").querySelector<HTMLElement>(`[data-r="${row}"][data-c="${col}"]`)!;
  };

  async function open(cells: Record<string, string>): Promise<void> {
    render(SheetScreen, { initial: { ...newSheet(""), cells, rows: 8, cols: 4 }, initialPath: null, onclose: () => {} });
    await screen.findByRole("grid");
  }

  it("shows no cell names or formulas, and protects the total", async () => {
    await open(expenses);
    await fireEvent.click(cell("B3"));
    expect(await screen.findByLabelText("Importe de Tornillos")).toBeTruthy();
    expect(screen.queryByLabelText(es.hoja.cellBox)).toBeNull();

    await fireEvent.click(cell("B4"));
    expect(await screen.findByText("Se calcula solo: es la suma de «Importe».")).toBeTruthy();
    expect(document.body.textContent).not.toContain("=SUMA");
    expect(cell("B4").getAttribute("aria-label")).not.toContain("SUMA(");
    await fireEvent.keyDown(cell("B4"), { key: "7" });
    expect(screen.queryByRole("textbox", { name: /Escribiendo/ })).toBeNull();
    expect(cell("B4").textContent).toContain("65,9");
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("a new line goes above the total, and one «Deshacer» takes it back", async () => {
    await open(expenses);
    await fireEvent.click(cell("B2"));
    await fireEvent.click(screen.getByRole("button", { name: t.addLine }));
    await waitFor(() => expect(cell("A5").textContent).toContain("Total"));
    expect(calls.find(([c]) => c === "sheet_add_line")?.[1]).toMatchObject({ row: 1, sheet: { cells: expenses } });
    const input = await screen.findByLabelText("Concepto, línea 4");
    await waitFor(() => expect(document.activeElement).toBe(input));
    // Enter goes on to the amount of the same line, ready to write.
    await fireEvent.input(input, { target: { value: "Cinta" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    const amount = await screen.findByLabelText("Importe de Cinta");
    await fireEvent.input(amount, { target: { value: "10" } });
    await fireEvent.keyDown(amount, { key: "Enter" });
    await waitFor(() => expect(cell("B5").textContent).toContain("75,9"));

    const undo = screen.getAllByRole("button", { name: es.hoja.undo })[0]!;
    for (let i = 0; i < 3; i++) await fireEvent.click(undo);
    await waitFor(() => expect(cell("A4").textContent).toContain("Total"));
    expect(cell("B4").textContent).toContain("65,9");
  });

  it("a ready-made list only has to be filled in", async () => {
    await open({});
    await fireEvent.click(await screen.findByRole("button", { name: t.starters.materials.name }));
    await fireEvent.click(cell("B2"));
    for (const [name, value] of [["Cantidad, línea 2", "3"], ["Precio, línea 2", "4,50"]] as const) {
      const input = await screen.findByLabelText(name);
      await fireEvent.input(input, { target: { value } });
      await fireEvent.keyDown(input, { key: "Enter" });
    }
    await waitFor(() => expect(cell("D2").textContent).toContain("13,50"));
    expect(cell("D8").textContent).toContain("13,50");
    expect(cell("D3").textContent?.trim()).toBe("");
  });

  it("explains in plain words why it cannot add up", async () => {
    await open({ A1: "Hola" });
    await fireEvent.click(screen.getByRole("button", { name: t.addUp }));
    await waitFor(() => expect(calls.some(([c]) => c === "sheet_add_up")).toBe(true));
    expect(cell("A1").textContent).toContain("Hola");
  });

  it("makes a quote of the list, sending what the cells show", async () => {
    await open(expenses);
    await fireEvent.click(screen.getByRole("button", { name: es.hoja.toDocument.button }));
    await fireEvent.click(await screen.findByRole("button", { name: es.facturas.kinds.presupuesto }));
    await waitFor(() => expect(calls.some(([c]) => c === "document_from_list")).toBe(true));
    const sent = calls.find(([c]) => c === "document_from_list")![1] as { kind: string; rows: unknown[][] };
    expect(sent.kind).toBe("presupuesto");
    expect(sent.rows[1]!.slice(0, 2)).toEqual([
      { text: "Placas", number: null },
      { text: "45,9", number: 45.9 },
    ]);
    await waitFor(() => expect(takeWantedDocument()).toBe("doc-9"));
  });

  it("changes to the Excel way and remembers it", async () => {
    await open(expenses);
    await fireEvent.click(screen.getByRole("button", { name: t.toExcel }));
    await fireEvent.click(cell("B4"));
    const bar = (await screen.findByLabelText("Contenido de B4")) as HTMLInputElement;
    expect(bar.value).toBe("=SUMA(B2:B3)");
    cleanup();
    await open(expenses);
    expect(screen.getByLabelText(es.hoja.cellBox)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.toEasy }));
    expect(screen.queryByLabelText(es.hoja.cellBox)).toBeNull();
  });
});
