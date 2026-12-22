import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { settled } from "../../lib/api/client";
import { es } from "../../lib/i18n/es";
import { getToasts } from "../../lib/ui/toast.svelte";
import EditorHome from "../editor/EditorHome.svelte";
import { keepUnsaved, takeUnsaved } from "../editor/unsaved";
import { parseCellName } from "./address";
import { saveEasyMode } from "./easy";
import { newSheet, parseSheet, serializeSheet } from "./ohoja";

const t = es.hoja;
const NBSP = " ";
const FOLDER = "/datos/Documentos/opendocx"; // invented

type Calls = [string, Record<string, unknown> | undefined][];

/** Fake backend: one recent sheet (invented data); `fail` makes those commands fail. */
function backend(fail: string[] = []): Calls {
  const calls: Calls = [];
  const recent = newSheet("Notas de redes");
  recent.cells = { A1: "Examen", B1: "7,5", A2: "Prácticas", B2: "9", A3: "Media", B3: "=PROMEDIO(B1:B2)" };
  recent.formats = { B3: "number" };
  mockIPC((command, args) => {
    calls.push([command, args as Record<string, unknown> | undefined]);
    if (fail.includes(command)) throw { code: "io" };
    switch (command) {
      case "odoc_recent":
        return [{ path: `${FOLDER}/Notas de redes.ohoja`, title: "Notas de redes", opened_ms: 0 }];
      case "odoc_folder":
        return { picker: true, docs: [] };
      case "odoc_open_recent":
        return { path: `${FOLDER}/Notas de redes.ohoja`, content: serializeSheet(recent) };
      case "odoc_create":
        return { path: `${FOLDER}/Hoja.ohoja`, title: "", opened_ms: 1 };
      case "odoc_save":
      case "odoc_backup":
        return null;
      case "sheet_export_xlsx":
        return `${FOLDER}/Hoja.xlsx`;
      case "editor_save_export":
        return `${FOLDER}/Hoja.csv`;
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

async function noViolations(): Promise<void> {
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes[0]?.html}`)).toEqual([]);
}

function cell(name: string): HTMLElement {
  const { row, col } = parseCellName(name)!;
  return screen.getByRole("grid").querySelector<HTMLElement>(`[data-r="${row}"][data-c="${col}"]`)!;
}

/** Types `text` into the active cell with Enter or F2, then presses `finish` in the cell's box. */
async function typeIn(name: string, text: string, finish = "Enter"): Promise<void> {
  await fireEvent.keyDown(cell(name), { key: "F2" });
  const input = await screen.findByRole("textbox", { name: t.editing.replace("{cell}", name) });
  await fireEvent.input(input, { target: { value: text } });
  await fireEvent.keyDown(input, { key: finish });
}

async function openNewSheet(): Promise<HTMLElement> {
  render(EditorHome);
  await fireEvent.click(await screen.findByRole("button", { name: new RegExp(es.editor.newSheet) }));
  return screen.findByRole("grid");
}

describe("spreadsheet", () => {
  beforeEach(() => {
    saveEasyMode(false); // The Excel way: cell names and formulas.
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(async () => {
    cleanup();
    await settled();
    takeUnsaved();
    localStorage.clear();
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("is a keyboard grid: arrows, Enter/F2 to write, Esc to cancel, one tab stop", async () => {
    const calls = backend();
    const grid = await openNewSheet();
    expect(screen.getByRole("heading", { name: t.emptyTitle })).toBeTruthy();
    await noViolations();
    expect(grid.querySelectorAll('[tabindex="0"]')).toHaveLength(1);

    // Enter writes in A1 and goes down; typing a digit starts writing too.
    cell("A1").focus();
    await typeIn("A1", "10,5");
    expect(document.activeElement).toBe(cell("A2"));
    await fireEvent.keyDown(cell("A2"), { key: "4" });
    const a2 = screen.getByRole("textbox", { name: t.editing.replace("{cell}", "A2") });
    expect((a2 as HTMLInputElement).value).toBe("4");
    await fireEvent.input(a2, { target: { value: "4,5" } });
    await fireEvent.keyDown(a2, { key: "Enter" });
    await typeIn("A3", "=SUMA(A1:A2)");
    expect(cell("A1").textContent?.trim()).toBe("10,5");
    expect(cell("A3").textContent?.trim()).toBe("15");
    expect(screen.queryByRole("heading", { name: t.emptyTitle })).toBeNull();

    // The active cell says where it is, what it shows and its formula.
    await fireEvent.keyDown(cell("A4"), { key: "ArrowUp" });
    expect(document.activeElement).toBe(cell("A3"));
    expect(cell("A3").getAttribute("aria-label")).toBe("A3: 15, fórmula =SUMA(A1:A2)");
    expect(grid.querySelectorAll('[tabindex="0"]')).toHaveLength(1);

    // Esc keeps what was there.
    await typeIn("A3", "=1", "Escape");
    expect(cell("A3").textContent?.trim()).toBe("15");
    expect(document.activeElement).toBe(cell("A3"));
    expect(screen.getByText(t.announceCancel.replace("{cell}", "A3"))).toBeTruthy();

    await fireEvent.keyDown(cell("A3"), { key: "ArrowRight" });
    expect(document.activeElement).toBe(cell("B3"));
    await fireEvent.keyDown(cell("B3"), { key: "Home", ctrlKey: true });
    expect(document.activeElement).toBe(cell("A1"));
    // Tab is not kept by the grid (no trap): the browser moves on to the next control.
    expect(await fireEvent.keyDown(cell("A1"), { key: "Tab" })).toBe(true);

    // The first change creates the file; the sheet is saved as typed, never the results.
    await waitFor(() => expect(calls.some(([c]) => c === "odoc_create")).toBe(true), { timeout: 3000 });
    const created = parseSheet(calls.find(([c]) => c === "odoc_create")![1]!.content as string);
    expect(created.cells).toEqual({ A1: "10,5", A2: "4,5", A3: "=SUMA(A1:A2)" });
    await noViolations();
  });

  it("explains formula errors in plain Spanish and formats a selected block in euros", async () => {
    backend();
    await openNewSheet();
    cell("A1").focus();
    await typeIn("A1", "1234,5");
    await typeIn("A2", "20");
    await typeIn("A3", "=A1/0");
    const error = cell("A3");
    expect(error.textContent).toContain("#¡DIV/0!");
    expect(error.textContent).toContain("⚠");
    await fireEvent.keyDown(cell("A4"), { key: "ArrowUp" });
    expect(cell("A3").getAttribute("aria-label")).toContain(es.hoja.errors.DIV_BY_ZERO);
    // The formula bar is described by the error, shown next to it.
    const bar = screen.getByRole("textbox", { name: t.content.replace("{cell}", "A3") });
    expect((bar as HTMLInputElement).value).toBe("=A1/0");
    const problem = document.getElementById(bar.getAttribute("aria-describedby")!)!;
    expect(problem.textContent).toContain(t.problemTitle.replace("{cell}", "A3"));
    expect(problem.textContent).toContain(`#¡DIV/0!: ${es.hoja.errors.DIV_BY_ZERO}`);

    // Shift + arrows select a block; the format applies to all of it.
    await fireEvent.keyDown(cell("A3"), { key: "Home", ctrlKey: true });
    await fireEvent.keyDown(cell("A1"), { key: "ArrowDown", shiftKey: true });
    expect(cell("A1").getAttribute("aria-selected")).toBe("true");
    expect(cell("A2").getAttribute("aria-selected")).toBe("true");
    expect(cell("A3").getAttribute("aria-selected")).toBe("false");
    expect(screen.getByText(t.announceSelected.replace("{range}", "A1:A2").replace("{n}", "2"))).toBeTruthy();
    const format = screen.getByLabelText(t.formatsLabel) as HTMLSelectElement;
    await fireEvent.change(format, { target: { value: "currency" } });
    expect(cell("A1").textContent?.trim()).toBe(`1.234,50${NBSP}€`);
    expect(cell("A2").textContent?.trim()).toBe(`20,00${NBSP}€`);
    expect(format.value).toBe("currency");

    // Delete empties the block, and the formula that used it changes.
    cell("A2").focus();
    await fireEvent.keyDown(cell("A2"), { key: "Delete" });
    expect(cell("A1").textContent?.trim()).toBe("");
    expect(cell("A3").textContent).toContain("#¡DIV/0!");
    await noViolations();
  });

  it("undoes and redoes an erased block, a format and a typed cell (Ctrl+Z, Ctrl+Y and the buttons)", async () => {
    backend();
    await openNewSheet();
    const undo = screen.getByRole("button", { name: t.undo });
    const redo = screen.getByRole("button", { name: t.redo });
    expect(undo.getAttribute("aria-disabled")).toBe("true");
    const said = () => screen.getAllByRole("status").map((s) => s.textContent).join(" ");
    cell("A1").focus();
    await typeIn("A1", "5");
    await typeIn("A2", "7");
    await typeIn("A3", "=SUMA(A1:A2)");
    expect(undo.getAttribute("aria-disabled")).toBe("false");

    // Supr empties the whole block, and says how to get it back.
    await fireEvent.keyDown(cell("A4"), { key: "Home", ctrlKey: true });
    await fireEvent.keyDown(cell("A1"), { key: "ArrowDown", shiftKey: true });
    await fireEvent.keyDown(cell("A2"), { key: "Delete" });
    expect(cell("A1").textContent?.trim()).toBe("");
    expect(cell("A3").textContent?.trim()).toBe("0");
    expect(said()).toContain(t.announceClearedMany.replace("{n}", "2").replace("{range}", "A1:A2"));

    // Ctrl+Z brings both cells back and selects them; Ctrl+Y empties them again.
    await fireEvent.keyDown(cell("A2"), { key: "z", ctrlKey: true });
    expect(cell("A1").textContent?.trim()).toBe("5");
    expect(cell("A2").textContent?.trim()).toBe("7");
    expect(cell("A3").textContent?.trim()).toBe("12");
    expect(cell("A2").getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(cell("A1"));
    expect(said()).toContain(t.undone.replace("{range}", "A1:A2"));
    await fireEvent.keyDown(cell("A1"), { key: "y", ctrlKey: true });
    expect(cell("A3").textContent?.trim()).toBe("0");
    await fireEvent.click(undo);
    expect(cell("A3").textContent?.trim()).toBe("12");
    expect(redo.getAttribute("aria-disabled")).toBe("false");

    // A format is undone too; a new change forgets what could be redone.
    await fireEvent.change(screen.getByLabelText(t.formatsLabel), { target: { value: "currency" } });
    expect(cell("A1").textContent?.trim()).toBe(`5,00${NBSP}€`);
    await fireEvent.click(undo);
    expect(cell("A1").textContent?.trim()).toBe("5");
    await typeIn("A1", "6");
    expect(redo.getAttribute("aria-disabled")).toBe("true");
    await fireEvent.click(redo);
    expect(said()).toContain(t.nothingToRedo);
    await fireEvent.click(undo);
    expect(cell("A1").textContent?.trim()).toBe("5");
    await noViolations();
  });

  it("writes through the formula bar and goes to a cell typed in the cell box", async () => {
    backend();
    await openNewSheet();
    const box = screen.getByRole("textbox", { name: t.cellBox });
    expect((box as HTMLInputElement).value).toBe("A1");
    await fireEvent.input(box, { target: { value: "c4" } });
    await fireEvent.keyDown(box, { key: "Enter" });
    expect(document.activeElement).toBe(cell("C4"));

    const bar = screen.getByRole("textbox", { name: t.content.replace("{cell}", "C4") });
    bar.focus();
    await fireEvent.input(bar, { target: { value: "=2×3+1" } });
    await fireEvent.keyDown(bar, { key: "Enter" });
    expect(cell("C4").textContent?.trim()).toBe("7");
    expect(document.activeElement).toBe(cell("C4"));

    // Started by typing, an arrow keeps the text and moves on; after F2 it moves inside the text.
    await fireEvent.keyDown(cell("C4"), { key: "8" });
    const typed = screen.getByRole("textbox", { name: t.editing.replace("{cell}", "C4") });
    expect(await fireEvent.keyDown(typed, { key: "ArrowRight" })).toBe(false);
    expect(cell("C4").textContent?.trim()).toBe("8");
    expect(document.activeElement).toBe(cell("D4"));
    await fireEvent.keyDown(cell("D4"), { key: "F2" });
    const f2 = screen.getByRole("textbox", { name: t.editing.replace("{cell}", "D4") });
    expect(await fireEvent.keyDown(f2, { key: "ArrowLeft" })).toBe(true);
    expect(document.activeElement).toBe(f2);
    await fireEvent.keyDown(f2, { key: "Escape" });

    await fireEvent.input(box, { target: { value: "ZZ9" } });
    await fireEvent.keyDown(box, { key: "Enter" });
    const message = document.getElementById(box.getAttribute("aria-describedby")!)!;
    expect(message.getAttribute("role")).toBe("alert");
    expect(message.textContent).toContain("«ZZ9» no es una celda");
    expect(box.getAttribute("aria-invalid")).toBe("true");
  });

  it("keeps a sheet that could not be saved when the screen closes", async () => {
    const calls = backend(["odoc_create"]);
    await openNewSheet();
    cell("A1").focus();
    await typeIn("A1", "=2+3");
    cleanup();
    await settled();
    const kept = takeUnsaved();
    expect(kept?.kind).toBe("sheet");
    expect(kept?.doc).toMatchObject({ format: "opendocx-ohoja", cells: { A1: "=2+3" } });
    const copy = calls.find(([c, a]) => c === "odoc_backup" && a?.force === true);
    expect(parseSheet(copy![1]!.content as string).cells).toEqual({ A1: "=2+3" });

    // «Word y Excel» opens it again, still to be saved.
    keepUnsaved(kept!);
    render(EditorHome);
    await screen.findByRole("grid");
    expect(cell("A1").textContent?.trim()).toBe("5");
    expect(screen.getByText(es.editor.status.dirty)).toBeTruthy();
  });

  it("opens a recent sheet with its results and fills the example of an empty one", async () => {
    backend();
    render(EditorHome);
    const open = await screen.findByRole("button", { name: "Notas de redes" });
    expect(open.closest("li")?.textContent).toContain(t.kind);
    await fireEvent.click(open);
    await screen.findByRole("grid", { name: /Notas de redes/ });
    expect(cell("B3").textContent?.trim()).toBe("8,25");
    expect(screen.queryByRole("heading", { name: t.emptyTitle })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: new RegExp(es.editor.back) }));
    await fireEvent.click(await screen.findByRole("button", { name: new RegExp(es.editor.newSheet) }));
    await screen.findByRole("grid");
    await fireEvent.click(screen.getByRole("button", { name: t.example }));
    expect(cell("B6").textContent?.trim()).toBe(`109,75${NBSP}€`);
    expect(document.activeElement).toBe(cell("B6"));
  });

  it("opens a CSV, says what was left out, and exports to .xlsx and CSV (task 5.4)", async () => {
    const calls = backend();
    render(EditorHome);
    await screen.findByRole("button", { name: es.editor.import });
    // Invented data; the 53rd column does not fit (A…AZ).
    const wide = Array.from({ length: 53 }, (_, i) => String(i + 1)).join(";");
    const csv = `\uFEFFConcepto;Importe\r\nPladur;1234,5\r\nTornillos;20\r\n${wide}\r\n`;
    const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
    expect(input.accept).toContain(".xlsx");
    Object.defineProperty(input, "files", { value: [new File([csv], "obra.csv", { type: "text/csv" })], configurable: true });
    await fireEvent.change(input);
    await screen.findByRole("grid", { name: /obra/ });
    expect(cell("B2").textContent?.trim()).toBe("1234,5");
    const cut = t.imported.cut.replace("{rows}", "1000").replace("{cols}", "52");
    await waitFor(() => expect(screen.getAllByRole("status").some((s) => s.textContent?.includes(cut))).toBe(true));
    await noViolations();
    await fireEvent.click(screen.getByRole("button", { name: t.imported.close }));
    expect(screen.queryByText(cut)).toBeNull();

    await fireEvent.click(cell("B5"));
    await typeIn("B5", "=SUMA(B2:B3)");
    await fireEvent.click(screen.getByRole("button", { name: t.exportXlsx }));
    await waitFor(() => expect(calls.some(([c]) => c === "sheet_export_xlsx")).toBe(true));
    const model = JSON.parse(calls.find(([c]) => c === "sheet_export_xlsx")![1]!.content as string);
    expect(model.title).toBe("obra");
    expect(model.cells).toContainEqual({
      row: 4,
      col: 1,
      value: { kind: "formula", formula: "SUM(B2:B3)", result: { kind: "number", value: 1254.5 } },
    });
    const saved = es.editor.exported.replace("{path}", `${FOLDER}/Hoja.xlsx`);
    await waitFor(() => expect(getToasts().some((toast) => toast.text === saved)).toBe(true));

    // CSV: «;» and BOM are chosen first; here «,» without BOM.
    await fireEvent.click(screen.getByRole("button", { name: t.exportCsv }));
    const dialog = await screen.findByRole("dialog", { name: t.csv.title });
    expect((screen.getByRole("radio", { name: t.csv.semicolon }) as HTMLInputElement).checked).toBe(true);
    expect((screen.getByRole("radio", { name: t.csv.bom }) as HTMLInputElement).checked).toBe(true);
    await noViolations();
    await fireEvent.click(screen.getByRole("radio", { name: t.csv.comma }));
    await fireEvent.click(screen.getByRole("radio", { name: t.csv.noBom }));
    await fireEvent.click(screen.getByRole("button", { name: t.csv.save }));
    expect(dialog.hasAttribute("open")).toBe(false);
    await waitFor(() => expect(calls.some(([c]) => c === "editor_save_export")).toBe(true));
    const body = new Uint8Array(calls.find(([c]) => c === "editor_save_export")![1] as unknown as ArrayBuffer);
    const head = new DataView(body.buffer, body.byteOffset).getUint32(0, true);
    expect(JSON.parse(new TextDecoder().decode(body.subarray(4, 4 + head)))).toEqual({ format: "csv", title: "obra" });
    const file = body.subarray(4 + head);
    expect(file[0]).toBe(0x43); // «C», no BOM
    const text = new TextDecoder().decode(file);
    expect(text.split("\r\n").slice(0, 3)).toEqual([
      `Concepto,Importe${",".repeat(50)}`,
      `Pladur,"1234,5"${",".repeat(50)}`,
      `Tornillos,20${",".repeat(50)}`,
    ]);
    expect(text).toContain(`,"1254,5",`);
  });

  it("copies a formula with its format, pastes it one cell away and undoes it at once", async () => {
    backend();
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Notas de redes" }));
    await screen.findByRole("grid");
    const clipboard = { text: "", setData: (_: string, v: string) => (clipboard.text = v), getData: () => clipboard.text };
    await fireEvent.click(cell("B3"));
    await fireEvent.copy(cell("B3"), { clipboardData: clipboard });
    expect(clipboard.text).toBe("8,25");
    await fireEvent.click(cell("C3"));
    await fireEvent.paste(cell("C3"), { clipboardData: clipboard });
    // PROMEDIO(C1:C2) of two empty cells: the reference moved with the formula.
    const bar = screen.getByLabelText(t.content.replace("{cell}", "C3")) as HTMLInputElement;
    await waitFor(() => expect(bar.value).toBe("=PROMEDIO(C1:C2)"));
    await fireEvent.click(screen.getByRole("button", { name: t.undo }));
    await waitFor(() => expect(bar.value).toBe(""));

    // A block from another program, tab-separated.
    clipboard.text = "Lunes\t2\r\nMartes\t3\r\n";
    await fireEvent.click(cell("D1"));
    await fireEvent.paste(cell("D1"), { clipboardData: clipboard });
    await waitFor(() => expect(cell("E2").textContent).toContain("3"));
    expect(cell("D2").textContent).toContain("Martes");
  });

  it("brings an automatic copy back and keeps what was there as another copy", async () => {
    const calls = backend();
    const old = newSheet("Notas de redes");
    old.cells = { A1: "Versión de ayer" };
    const known = calls;
    mockIPC((command, args) => {
      known.push([command, args as Record<string, unknown> | undefined]);
      if (command === "odoc_backups") return [1_760_000_000_000];
      if (command === "odoc_read_backup") return serializeSheet(old);
      if (command === "odoc_create") return { path: `${FOLDER}/Hoja.ohoja`, title: "", opened_ms: 1 };
      return command === "odoc_folder" ? { picker: true, docs: [] } : command === "odoc_recent" ? [] : null;
    });
    await openNewSheet();
    await typeIn("A1", "Hoy");
    await fireEvent.click(screen.getByRole("button", { name: t.backups }));
    await fireEvent.click(await screen.findByRole("button", { name: /^Recuperar/ }));
    await fireEvent.click(await screen.findByRole("button", { name: es.editor.backups.confirmYes }));
    await waitFor(() => expect(cell("A1").textContent).toContain("Versión de ayer"));
    const kept = known.find(([name, args]) => name === "odoc_backup" && args?.force === true);
    expect(parseSheet(kept?.[1]?.content as string).cells.A1).toBe("Hoy");
  });
});
