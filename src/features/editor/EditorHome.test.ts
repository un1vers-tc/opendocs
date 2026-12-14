import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import { getToasts } from "../../lib/ui/toast.svelte";
import EditorHome from "./EditorHome.svelte";
import { newDocument, parseOdoc, serialize } from "./odoc";

const FOLDER = "/datos/opendocx"; // invented
const doc = (title: string, ms: number) => ({ path: `${FOLDER}/${title}.odoc`, title, opened_ms: ms });

// jsdom has no layout: ProseMirror asks for rectangles when it scrolls to the cursor.
if (!("getClientRects" in Range.prototype)) {
  Object.assign(Range.prototype, {
    getClientRects: () => ({ length: 0, item: () => null, [Symbol.iterator]: [][Symbol.iterator] }),
    getBoundingClientRect: () => new DOMRect(),
  });
}

describe("documents home on a phone", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("lists every document of the folder instead of the file dialog", async () => {
    const opened: unknown[] = [];
    let recent = [doc("Apuntes", 2)];
    mockIPC((command, args) => {
      switch (command) {
        case "odoc_recent":
          return recent;
        case "odoc_folder":
          return { picker: false, docs: [doc("Apuntes", 2), doc("Tema 11", 1)] };
        case "odoc_forget":
          recent = [];
          return null;
        case "odoc_open_recent":
          opened.push(args);
          throw { code: "io" }; // the editor itself is tested elsewhere
        default:
          throw { code: "unknown" };
      }
    });
    render(EditorHome);
    expect(await screen.findByRole("heading", { name: es.editor.allDocs })).toBeTruthy();
    expect(screen.queryByRole("button", { name: es.editor.open })).toBeNull();

    // «Quitar de la lista» keeps its visible words first (WCAG 2.5.3) and says where the file is.
    await fireEvent.click(screen.getByRole("button", { name: es.editor.forgetLabel.replace("{t}", "Apuntes") }));
    const said = es.editor.forgottenPhone.replace("{t}", "Apuntes");
    await waitFor(() => expect(getToasts().map((t) => t.text)).toContain(said));

    // An older document, out of the recent list, can still be opened.
    await fireEvent.click(screen.getByRole("button", { name: "Tema 11" }));
    await waitFor(() => expect(opened).toEqual([{ path: `${FOLDER}/Tema 11.odoc` }]));
  });

  it("gives a «Guardar como…» copy its own id, so its automatic copies are its own", async () => {
    const original = newDocument("Apuntes");
    const sent: [string, Record<string, unknown>][] = [];
    mockIPC((command, args) => {
      sent.push([command, args as Record<string, unknown>]);
      switch (command) {
        case "odoc_recent":
          return [doc("Apuntes", 1)];
        case "odoc_open_recent":
          return { path: `${FOLDER}/Apuntes.odoc`, content: serialize(original) };
        case "odoc_save_as":
          return doc("Apuntes (2)", 2);
        case "odoc_save":
        case "odoc_backup":
          return null;
        default:
          throw { code: "unknown" };
      }
    });
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    await fireEvent.click(await screen.findByRole("tab", { name: es.editor.tabs.exportar }));
    await fireEvent.click(screen.getByRole("button", { name: es.editor.tools.saveAs }));
    await waitFor(() => expect(sent.some(([c]) => c === "odoc_save_as")).toBe(true));
    const copyId = parseOdoc(sent.find(([c]) => c === "odoc_save_as")![1].content as string).id;
    expect(copyId).not.toBe(original.id);

    // Later saves go to the copy, with the copy's id.
    await fireEvent.input(screen.getByRole("textbox", { name: es.editor.docTitle }), { target: { value: "Copia" } });
    await waitFor(() => expect(sent.some(([c]) => c === "odoc_save")).toBe(true), { timeout: 3000 });
    const saved = sent.filter(([c]) => c === "odoc_save").at(-1)![1];
    expect(saved.path).toBe(`${FOLDER}/Apuntes (2).odoc`);
    expect(parseOdoc(saved.content as string).id).toBe(copyId);
  });
});
