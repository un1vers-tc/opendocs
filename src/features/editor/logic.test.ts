import { Editor } from "@tiptap/core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createAutosave, type SaveStatus } from "./autosave";
import { imageDataUrl } from "./images";
import { searchKey } from "./findReplace";
import { normalizeHref } from "./LinkDialog.svelte";
import { classPaper, fillPageFields, newDocument, pageFieldParts, parseOdoc, serialize } from "./odoc";
import { parseCm } from "./PageSetupDialog.svelte";
import { editorExtensions } from "./setup";
import { documentWords } from "./spell";
import { textStats } from "./stats";

function makeEditor(html: string): Editor {
  return new Editor({ extensions: editorExtensions({ onEscape: () => {} }), content: html });
}

describe(".odoc format", () => {
  it("round-trips and refuses what is not a document", () => {
    const doc = classPaper(
      { author: "Alumna Inventada", subject: "Redes", title: "Cableado", sections: ["Introducción"] },
      new Date("2026-12-14T10:00:00Z"),
    );
    expect(parseOdoc(serialize(doc))).toEqual(doc);
    expect(() => parseOdoc("{}")).toThrow("odoc_invalid");
    expect(() => parseOdoc(JSON.stringify({ ...doc, version: 99 }))).toThrow("odoc_too_new");
    expect(() => parseOdoc(JSON.stringify({ ...doc, id: "../x" }))).toThrow("odoc_invalid");
  });

  it("drops pictures that would load from the network", () => {
    const doc = newDocument("x");
    doc.content = {
      type: "doc",
      content: [
        { type: "image", attrs: { src: "https://example.com/a.png", alt: "a" } },
        { type: "image", attrs: { src: "data:image/png;base64,iVBORw0KGgo=", alt: "b" } },
      ],
    };
    expect(parseOdoc(serialize(doc)).content.content?.map((n) => n.attrs?.alt)).toEqual(["b"]);
  });

  it("reads page-number fields with or without accents", () => {
    expect(pageFieldParts("Página {página} de {PAGINAS}")).toEqual([
      { kind: "text", text: "Página " },
      { kind: "page" },
      { kind: "text", text: " de " },
      { kind: "pages" },
    ]);
    expect(fillPageFields("{pagina}/{páginas}", 2, 5)).toBe("2/5");
  });
});

describe("editing", () => {
  let editor: Editor | undefined;
  afterEach(() => editor?.destroy());

  it("finds and replaces inside formatted text, keeping the format", () => {
    editor = makeEditor("<p>Hola <strong>casa</strong> y Casa</p><p>casa</p>");
    editor.commands.setSearch("casa");
    expect(searchKey.getState(editor.state)?.matches).toHaveLength(3);
    editor.commands.setSearch("casa", true);
    expect(searchKey.getState(editor.state)?.matches).toHaveLength(2);
    editor.commands.replaceAll("hogar");
    expect(editor.getHTML()).toBe("<p>Hola <strong>hogar</strong> y Casa</p><p>hogar</p>");
  });

  it("checks whole words, skipping code and numbers", () => {
    editor = makeEditor("<p>ca<strong>sa</strong> 2026 a <code>kasa</code></p><pre><code>kasa</code></pre>");
    expect(documentWords(editor.state.doc).map((w) => w.word)).toEqual(["casa"]);
  });

  it("indents and sets the line spacing of paragraphs", () => {
    editor = makeEditor("<p>Uno</p>");
    editor.chain().selectAll().indent().indent().setLineSpacing("1.5").run();
    expect(editor.getHTML()).toBe('<p style="line-height: 1.5; margin-left: 2.54cm;">Uno</p>');
  });

  it("keeps only safe links", () => {
    editor = makeEditor('<p><a href="javascript:alert(1)">x</a> <a href="https://ejemplo.es">y</a></p>');
    expect(editor.getHTML()).not.toContain("javascript:");
    expect(normalizeHref("www.ejemplo.es")).toBe("https://www.ejemplo.es");
    expect(normalizeHref("nombre@ejemplo.es")).toBe("mailto:nombre@ejemplo.es");
    expect(normalizeHref("javascript:alert(1)")).toBeNull();
  });
});

describe("small helpers", () => {
  it("counts words and characters", () => {
    expect(textStats("Hola, mundo.\nEs el 14-12-2026.")).toEqual({ words: 5, characters: 29 });
  });

  it("reads margins in cm with a comma or a dot", () => {
    expect(parseCm("2,5")).toBe(25);
    expect(parseCm("1.27")).toBe(12.7);
    expect(parseCm("6")).toBeNull();
    expect(parseCm("dos")).toBeNull();
  });

  it("autosaves once, 1.5 s after the last change", async () => {
    vi.useFakeTimers();
    const statuses: SaveStatus[] = [];
    const save = vi.fn(async () => {});
    const autosave = createAutosave({ save, onStatus: (s) => statuses.push(s) });
    autosave.touch();
    await vi.advanceTimersByTimeAsync(1000);
    autosave.touch();
    await vi.advanceTimersByTimeAsync(1400);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(100);
    expect(save).toHaveBeenCalledTimes(1);
    expect(statuses.at(-1)).toBe("saved");

    // A failed save is reported: leaving the screen can then ask first.
    const full = new Error("disco lleno");
    save.mockRejectedValue(full);
    autosave.touch();
    expect(await autosave.flush()).toBe(false);
    expect(statuses.at(-1)).toBe("error");
    expect(autosave.error).toBe(full);
    // Still pending: the next flush tries again.
    expect(await autosave.flush()).toBe(false);
    expect(save).toHaveBeenCalledTimes(3);

    save.mockResolvedValue(undefined);
    expect(await autosave.flush()).toBe(true);
    expect(autosave.error).toBeNull();

    // «Salir sin guardar»: nothing is left to save.
    save.mockRejectedValue(full);
    autosave.touch();
    autosave.discard();
    expect(await autosave.flush()).toBe(true);
    expect(save).toHaveBeenCalledTimes(4);
    vi.useRealTimers();
  });

  it("turns a GIF into a still PNG and keeps a small PNG as it is", async () => {
    vi.stubGlobal("createImageBitmap", async () => ({ width: 40, height: 30, close: () => {} }));
    const getContext = vi
      .spyOn(HTMLCanvasElement.prototype, "getContext")
      .mockReturnValue({ drawImage: () => {} } as unknown as CanvasRenderingContext2D);
    const toDataURL = vi
      .spyOn(HTMLCanvasElement.prototype, "toDataURL")
      .mockImplementation((type?: string) => `data:${type};base64,UE5H`);
    try {
      const gif = new File([new Uint8Array([0x47, 0x49, 0x46, 0x38, 0x39, 0x61])], "baile.gif", { type: "image/gif" });
      expect(await imageDataUrl(gif)).toBe("data:image/png;base64,UE5H");
      const png = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], "esquema.png", { type: "image/png" });
      expect(await imageDataUrl(png)).toBe("data:image/png;base64,iVBORw==");
      expect(toDataURL).toHaveBeenCalledTimes(1);
    } finally {
      getContext.mockRestore();
      toDataURL.mockRestore();
      vi.unstubAllGlobals();
    }
  });
});
