import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import EditorHome from "./EditorHome.svelte";
import { CLASS_FOOTER, newDocument, parseOdoc, serialize } from "./odoc";

type Calls = [string, Record<string, unknown> | undefined][];

const FOLDER = "/datos/Documentos/opendocx";

// jsdom has no layout: ProseMirror asks for rectangles when it scrolls to the cursor.
if (!("getClientRects" in Range.prototype)) {
  Object.assign(Range.prototype, {
    getClientRects: () => ({ length: 0, item: () => null, [Symbol.iterator]: [][Symbol.iterator] }),
    getBoundingClientRect: () => new DOMRect(),
  });
}

/** Fake backend with one recent document (invented data). */
function backend(): Calls {
  const calls: Calls = [];
  mockIPC((command, args) => {
    calls.push([command, args as Record<string, unknown> | undefined]);
    switch (command) {
      case "odoc_recent":
        return [{ path: `${FOLDER}/Apuntes.odoc`, title: "Apuntes", opened_ms: 0 }];
      case "odoc_create":
        return { path: `${FOLDER}/Trabajo.odoc`, title: "Trabajo", opened_ms: 1 };
      case "odoc_author":
        return "Alumna Inventada";
      case "odoc_open_recent": {
        const doc = newDocument("Apuntes");
        doc.content = { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Una kasa bonita." }] }] };
        return { path: `${FOLDER}/Apuntes.odoc`, content: serialize(doc) };
      }
      case "spell_check":
        return (args as { words: string[] }).words.filter((w) => w === "kasa");
      case "spell_suggest":
        return ["casa", "rasa"];
      case "odoc_save":
      case "odoc_backup":
      case "odoc_set_author":
        return null;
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

describe("editor", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("lists recent documents and opens an accessible editor", async () => {
    backend();
    render(EditorHome);
    expect(await screen.findByRole("button", { name: "Apuntes" })).toBeTruthy();
    await noViolations();

    await fireEvent.click(screen.getByRole("button", { name: new RegExp(es.editor.newDoc) }));
    const text = await screen.findByRole("textbox", { name: es.editor.bodyLabel });
    expect(screen.getByRole("tablist", { name: es.editor.ribbon })).toBeTruthy();
    expect(screen.getByRole("toolbar", { name: es.editor.tabs.inicio })).toBeTruthy();
    await noViolations();

    // Esc inside the text goes back to the ribbon.
    text.focus();
    await fireEvent.keyDown(text, { key: "Escape" });
    expect(document.activeElement?.id).toBe("tab-rb-inicio");

    // One tab stop per toolbar; the arrows move inside it.
    const bold = screen.getByRole("button", { name: es.editor.tools.bold });
    bold.focus();
    await fireEvent.keyDown(bold, { key: "ArrowRight" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: es.editor.tools.italic }));
    const toolbar = screen.getByRole("toolbar", { name: es.editor.tabs.inicio });
    const stops = [...toolbar.querySelectorAll<HTMLElement>("[data-roving]")].filter((el) => el.tabIndex === 0);
    expect(stops).toHaveLength(1);
  });

  it("creates a class paper and saves it 1.5 s after a change, saying «Guardado»", async () => {
    const calls = backend();
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: new RegExp(es.editor.classPaper) }));
    const author = await screen.findByLabelText(new RegExp(es.editor.classDialog.author));
    await waitFor(() => expect((author as HTMLInputElement).value).toBe("Alumna Inventada"));
    await fireEvent.input(screen.getByLabelText(new RegExp(es.editor.classDialog.subject)), {
      target: { value: "Redes locales" },
    });
    await fireEvent.input(screen.getByLabelText(new RegExp(es.editor.classDialog.paperTitle)), {
      target: { value: "Cableado estructurado" },
    });
    await fireEvent.click(screen.getByRole("button", { name: es.editor.classDialog.create }));

    const title = await screen.findByRole("textbox", { name: es.editor.docTitle });
    await fireEvent.input(title, { target: { value: "Cableado estructurado (v2)" } });
    expect(calls.some(([c]) => c === "odoc_create")).toBe(false);

    await waitFor(() => expect(calls.some(([c]) => c === "odoc_create")).toBe(true), { timeout: 3000 });
    const sent = calls.find(([c]) => c === "odoc_create")![1]!.content as string;
    const doc = parseOdoc(sent);
    expect(doc.title).toBe("Cableado estructurado (v2)");
    expect(doc.header).toBe("Alumna Inventada — Redes locales");
    expect(doc.footer).toBe(CLASS_FOOTER);
    expect(doc.style).toEqual({ font: "sans", size_pt: 12, line_height: "1.5", align: "justify" });
    expect(doc.content.content?.[0]).toMatchObject({ type: "heading", attrs: { level: 1 } });
    await waitFor(() =>
      expect(screen.getAllByRole("status").some((s) => s.textContent === es.editor.status.saved)).toBe(true),
    );
    expect(calls.some(([c]) => c === "odoc_set_author")).toBe(true);
  });

  it("opens a recent document, finds words and fixes spelling from the keyboard", async () => {
    const calls = backend();
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const text = await screen.findByRole("textbox", { name: es.editor.bodyLabel });

    // Ctrl+F: the search field gets the focus and the count is announced.
    await fireEvent.keyDown(text, { key: "f", ctrlKey: true });
    const search = await screen.findByRole("searchbox", { name: es.editor.find.find });
    expect(document.activeElement).toBe(search);
    await fireEvent.input(search, { target: { value: "bonita" } });
    expect(await screen.findByText("1 de 1")).toBeTruthy();
    await noViolations();
    await fireEvent.keyDown(search, { key: "Escape" });
    expect(screen.queryByRole("searchbox")).toBeNull();

    // F7: the spelling panel shows the word and its suggestions as buttons.
    await fireEvent.keyDown(text, { key: "F7" });
    expect(await screen.findByText(es.editor.spell.word.replace("{w}", "kasa"), {}, { timeout: 3000 })).toBeTruthy();
    const fix = await screen.findByRole("button", { name: es.editor.spell.useSuggestion.replace("{s}", "casa") });
    await waitFor(() => expect(document.activeElement).toBe(fix));
    await noViolations();
    await fireEvent.click(fix);
    expect(await screen.findByText(es.editor.spell.none)).toBeTruthy();

    await waitFor(() => expect(calls.some(([c]) => c === "odoc_save")).toBe(true), { timeout: 3000 });
    const saved = calls.find(([c]) => c === "odoc_save")![1]!;
    expect(saved.path).toBe(`${FOLDER}/Apuntes.odoc`);
    expect(saved.content).toContain("Una casa bonita.");
  });
});
