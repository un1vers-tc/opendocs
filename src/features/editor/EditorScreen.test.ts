import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { settled } from "../../lib/api/client";
import { es } from "../../lib/i18n/es";
import { setTextSize } from "../../lib/ui/textSize.svelte";
import EditorHome from "./EditorHome.svelte";
import { CLASS_FOOTER, newDocument, parseOdoc, serialize } from "./odoc";
import { takeUnsaved } from "./unsaved";

type Calls = [string, Record<string, unknown> | undefined][];

const FOLDER = "/datos/Documentos/opendocx";

// jsdom has no layout: ProseMirror asks for rectangles when it scrolls to the cursor.
if (!("getClientRects" in Range.prototype)) {
  Object.assign(Range.prototype, {
    getClientRects: () => ({ length: 0, item: () => null, [Symbol.iterator]: [][Symbol.iterator] }),
    getBoundingClientRect: () => new DOMRect(),
  });
}

type Handler = (args: Record<string, unknown> | undefined) => unknown;

/** A document with one paragraph (invented data). */
function docWith(title: string, text: string): string {
  const doc = newDocument(title);
  doc.content = { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text }] }] };
  return serialize(doc);
}

/** Fake backend with one recent document (invented data); `overrides` replace commands. */
function backend(overrides: Record<string, Handler> = {}): Calls {
  const calls: Calls = [];
  mockIPC((command, args) => {
    calls.push([command, args as Record<string, unknown> | undefined]);
    const override = overrides[command];
    if (override) return override(args as Record<string, unknown> | undefined);
    switch (command) {
      case "odoc_recent":
        return [{ path: `${FOLDER}/Apuntes.odoc`, title: "Apuntes", opened_ms: 0 }];
      case "odoc_create":
        return { path: `${FOLDER}/Trabajo.odoc`, title: "Trabajo", opened_ms: 1 };
      case "odoc_author":
        return "Alumna Inventada";
      case "odoc_open_recent":
        return { path: `${FOLDER}/Apuntes.odoc`, content: docWith("Apuntes", "Una kasa bonita.") };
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
  }, { shouldMockEvents: true });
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
  afterEach(async () => {
    // Close the screen while the fake backend still answers, and forget what it kept.
    cleanup();
    await settled();
    takeUnsaved();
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

    // Title, header and footer have a visible name, not only a placeholder.
    for (const name of [es.editor.docTitle, es.editor.page.header, es.editor.page.footer]) {
      const field = screen.getByRole("textbox", { name });
      const label = field.closest("label")!.querySelector("span")!;
      expect(label.textContent).toBe(name);
      expect(label.className).not.toContain("sr-only");
    }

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
    // The word and its position are read out, and the suggestion says which word it fixes.
    const panel = screen.getByRole("region", { name: es.editor.spell.title });
    const live = within(panel).getAllByRole("status")[0]!;
    await waitFor(() => expect(live.textContent).toBe("«kasa» no está en el diccionario. Palabra 1 de 1."));
    expect(fix.getAttribute("aria-describedby")).toBeTruthy();
    expect(document.getElementById(fix.getAttribute("aria-describedby")!)?.textContent).toContain("«kasa»");
    await noViolations();

    // After the change the focus stays in the panel, never on a removed button.
    await fireEvent.click(fix);
    expect(panel.contains(document.activeElement)).toBe(true);
    expect(await screen.findByText(es.editor.spell.none, {}, { timeout: 3000 })).toBeTruthy();
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: es.editor.spell.close })),
    );
    expect(live.textContent).toBe(`${es.editor.spell.changed.replace("{s}", "casa")} ${es.editor.spell.none}`);

    await waitFor(() => expect(calls.some(([c]) => c === "odoc_save")).toBe(true), { timeout: 3000 });
    const saved = calls.find(([c]) => c === "odoc_save")![1]!;
    expect(saved.path).toBe(`${FOLDER}/Apuntes.odoc`);
    expect(saved.content).toContain("Una casa bonita.");
  });

  it("keeps the current text as a copy before bringing back an automatic copy", async () => {
    const AT = Date.UTC(2026, 11, 14, 9, 30);
    const calls = backend({
      odoc_backups: () => [AT],
      odoc_read_backup: () => docWith("Apuntes", "Texto de la copia."),
    });
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const text = await screen.findByRole("textbox", { name: es.editor.bodyLabel });

    await fireEvent.click(screen.getByRole("tab", { name: es.editor.tabs.exportar }));
    await fireEvent.click(screen.getByRole("button", { name: es.editor.tools.backups }));
    const restore = await screen.findByRole("button", { name: /^Recuperar la copia del / });
    await fireEvent.click(restore);

    // It asks first; nothing has changed yet.
    const yes = await screen.findByRole("button", { name: es.editor.backups.confirmYes });
    expect(document.activeElement?.textContent).toMatch(/^¿Recuperar la copia del /);
    expect(text.textContent).toBe("Una kasa bonita.");
    await noViolations();
    await fireEvent.click(yes);

    await waitFor(() => expect(text.textContent).toBe("Texto de la copia."));
    const kept = calls.find(([c, a]) => c === "odoc_backup" && a?.force === true);
    expect(kept).toBeTruthy();
    expect(parseOdoc(kept![1]!.content as string).content.content?.[0]).toMatchObject({
      content: [{ text: "Una kasa bonita." }],
    });
  });

  it("does not leave while the last changes are not saved, and says why", async () => {
    const calls = backend({
      odoc_save: () => {
        throw { code: "io" };
      },
    });
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const title = await screen.findByRole("textbox", { name: es.editor.docTitle });
    await fireEvent.input(title, { target: { value: "Apuntes de redes" } });

    // The reason is shown and read out at once (role="alert").
    const alert = await screen.findByText(new RegExp(es.errors.codes.io!), { selector: "[role=alert] p" }, { timeout: 3000 });
    expect(alert.textContent).toContain(es.editor.status.retryHint);
    expect(screen.getByRole("button", { name: es.editor.status.retry })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: new RegExp(es.editor.back) }));
    const dialog = await screen.findByRole("alertdialog", { name: es.editor.leave.title });
    expect(dialog.textContent).toContain(es.errors.codes.io);
    expect(screen.getByRole("textbox", { name: es.editor.bodyLabel })).toBeTruthy();
    await noViolations();

    // «Volver a intentar» fails again: the dialog stays and says so.
    await fireEvent.click(within(dialog).getByRole("button", { name: es.editor.status.retry }));
    await waitFor(() => expect(dialog.textContent).toContain(es.editor.leave.failedAgain));
    expect(screen.getByRole("textbox", { name: es.editor.docTitle })).toBeTruthy();

    // «Salir sin guardar» goes back to the list and keeps nothing.
    const saves = calls.filter(([c]) => c === "odoc_save").length;
    await fireEvent.click(within(dialog).getByRole("button", { name: es.editor.leave.discard }));
    expect(await screen.findByRole("button", { name: new RegExp(es.editor.newDoc) })).toBeTruthy();
    await new Promise((r) => setTimeout(r, 50));
    expect(calls.filter(([c]) => c === "odoc_save").length).toBe(saves);
  });

  it("opens the document again when its screen closed before it could be saved", async () => {
    const calls = backend({
      odoc_save: () => {
        throw { code: "io" };
      },
    });
    const first = render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const title = await screen.findByRole("textbox", { name: es.editor.docTitle });
    await fireEvent.input(title, { target: { value: "Apuntes sin guardar" } });

    // Another tab is chosen: the screen goes away without asking.
    first.unmount();
    await waitFor(() => expect(calls.some(([c, a]) => c === "odoc_backup" && a?.force === true)).toBe(true));
    const copy = calls.find(([c, a]) => c === "odoc_backup" && a?.force === true)![1]!;
    expect(parseOdoc(copy.content as string).title).toBe("Apuntes sin guardar");

    // Back to «Word y Excel»: the same text, still waiting to be saved.
    render(EditorHome);
    const again = await screen.findByRole("textbox", { name: es.editor.docTitle });
    expect((again as HTMLInputElement).value).toBe("Apuntes sin guardar");
    expect(screen.getByText(es.editor.status.dirty)).toBeTruthy();
  });

  it("closing the window waits for the save, and asks when it fails", async () => {
    mockWindows("main");
    let failing = true;
    const calls = backend({
      odoc_save: () => {
        if (failing) throw { code: "io" };
        return null;
      },
      "plugin:window|destroy": () => null,
    });
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const title = await screen.findByRole("textbox", { name: es.editor.docTitle });
    // The listener is registered once the window API has answered.
    await new Promise((r) => setTimeout(r, 20));

    // The save fails: the window stays open and the dialog asks.
    await fireEvent.input(title, { target: { value: "Apuntes de redes" } });
    await emit("tauri://close-requested");
    const dialog = await screen.findByRole("alertdialog", { name: es.editor.leave.title });
    expect(calls.some(([c]) => c === "plugin:window|destroy")).toBe(false);

    // It works on the second try: then the window closes.
    failing = false;
    await fireEvent.click(within(dialog).getByRole("button", { name: es.editor.status.retry }));
    await waitFor(() => expect(calls.some(([c]) => c === "plugin:window|destroy")).toBe(true));
    const saved = calls.filter(([c]) => c === "odoc_save").at(-1)![1]!;
    expect(parseOdoc(saved.content as string).title).toBe("Apuntes de redes");
  });

  it("saves at once when the app goes to the background", async () => {
    const calls = backend();
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    const title = await screen.findByRole("textbox", { name: es.editor.docTitle });
    await fireEvent.input(title, { target: { value: "Apuntes del móvil" } });

    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    try {
      document.dispatchEvent(new Event("visibilitychange"));
      // Well before the 1.5 s pause.
      await waitFor(() => expect(calls.some(([c]) => c === "odoc_save")).toBe(true), { timeout: 500 });
    } finally {
      delete (document as { visibilityState?: unknown }).visibilityState;
    }
  });

  it("the «Márgenes» list never opens a dialog while you go through it", async () => {
    const doc = newDocument("Márgenes raros");
    doc.page.margins = { top: 20, right: 20, bottom: 20, left: 20 };
    backend({ odoc_open_recent: () => ({ path: `${FOLDER}/Apuntes.odoc`, content: serialize(doc) }) });
    render(EditorHome);
    await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
    await screen.findByRole("textbox", { name: es.editor.bodyLabel });
    await fireEvent.click(screen.getByRole("tab", { name: es.editor.tabs.diseno }));

    const margins = screen.getByRole("combobox", { name: es.editor.tools.margins }) as HTMLSelectElement;
    const custom = within(margins).getByRole("option", { name: es.editor.tools.marginsCustom }) as HTMLOptionElement;
    expect(margins.value).toBe("custom");
    expect(custom.disabled).toBe(true);

    await fireEvent.change(margins, { target: { value: "narrow" } });
    expect(screen.queryByRole("dialog", { name: es.editor.pageSetup.title })).toBeNull();
    expect(margins.value).toBe("narrow");
    // Preset margins: «Personalizados» is no longer offered.
    expect(within(margins).queryByRole("option", { name: es.editor.tools.marginsCustom })).toBeNull();
  });

  it("zooms the page, starting from the app's text size", async () => {
    setTextSize("grande");
    try {
      backend();
      render(EditorHome);
      await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
      const text = await screen.findByRole("textbox", { name: es.editor.bodyLabel });
      const page = text.closest<HTMLElement>(".page")!;
      const zoom = screen.getByRole("combobox", { name: es.editor.page.zoom }) as HTMLSelectElement;
      expect(zoom.value).toBe("125");
      expect(page.style.zoom).toBe("1.25");

      await fireEvent.change(zoom, { target: { value: "200" } });
      expect(page.style.zoom).toBe("2");
    } finally {
      setTextSize("normal");
    }
  });
});
