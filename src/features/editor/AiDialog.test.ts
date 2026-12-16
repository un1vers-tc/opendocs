import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AiStatus } from "../../lib/api/ai";
import { settled } from "../../lib/api/client";
import { es } from "../../lib/i18n/es";
import EditorHome from "./EditorHome.svelte";
import { newDocument, serialize } from "./odoc";
import { takeUnsaved } from "./unsaved";

const t = es.editor.ai;
const FOLDER = "/datos/Documentos/opendocx";
type Calls = [string, Record<string, unknown> | undefined][];

// jsdom has no layout: ProseMirror asks for rectangles when it scrolls to the cursor.
if (!("getClientRects" in Range.prototype)) {
  Object.assign(Range.prototype, {
    getClientRects: () => ({ length: 0, item: () => null, [Symbol.iterator]: [][Symbol.iterator] }),
    getBoundingClientRect: () => new DOMRect(),
  });
}

/** Invented document: two paragraphs. */
function apuntes(): string {
  const doc = newDocument("Apuntes");
  doc.content = {
    type: "doc",
    content: [
      { type: "paragraph", content: [{ type: "text", text: "Una kasa bonita." }] },
      { type: "paragraph", content: [{ type: "text", text: "Segundo párrafo." }] },
    ],
  };
  return serialize(doc);
}

const ON: AiStatus = {
  endpoint: "https://api.ejemplo.com/v1/chat/completions",
  model: "modelo-inventado",
  host: "api.ejemplo.com",
  local: false,
  secure: true,
  has_key: true,
  consent_at: "2026-12-14",
  enabled: true,
};

/** Fake backend; `answer` decides what «ai_run» returns (a promise lets the test wait). */
function backend(status: AiStatus, answer: (args: Record<string, unknown>) => unknown): Calls {
  const calls: Calls = [];
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "ai_status":
        return status;
      case "ai_run":
        return answer(args);
      case "odoc_recent":
        return [{ path: `${FOLDER}/Apuntes.odoc`, title: "Apuntes", opened_ms: 0 }];
      case "odoc_open_recent":
        return { path: `${FOLDER}/Apuntes.odoc`, content: apuntes() };
      case "spell_check":
        return [];
      case "odoc_author":
        return "";
      case "odoc_save":
      case "odoc_backup":
        return null;
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

async function openApuntes(): Promise<HTMLElement> {
  render(EditorHome);
  await fireEvent.click(await screen.findByRole("button", { name: "Apuntes" }));
  return screen.findByRole("textbox", { name: es.editor.bodyLabel });
}

describe("AI help in the editor", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(async () => {
    cleanup();
    await settled();
    takeUnsaved();
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("has no «Corregir» while the help is off", async () => {
    const calls = backend({ ...ON, enabled: false, consent_at: null }, () => "x");
    await openApuntes();
    await waitFor(() => expect(calls.some(([c]) => c === "ai_status")).toBe(true));
    expect(screen.queryByRole("button", { name: t.correct })).toBeNull();
    expect(calls.some(([c]) => c === "ai_run")).toBe(false);
  });

  it("says where the text goes, shows a preview and changes the text only when accepted", async () => {
    let reply: (text: string) => void = () => {};
    const calls = backend(ON, () => new Promise<string>((resolve) => (reply = resolve)));
    await openApuntes();

    // No selection: «Corregir» sends the paragraph where the cursor is.
    await fireEvent.click(await screen.findByRole("button", { name: t.correct }));
    const dialog = await screen.findByRole("dialog", { name: t.correctTitle });
    await waitFor(() =>
      expect(within(dialog).getByRole("status").textContent).toBe("Enviando a api.ejemplo.com…"),
    );
    expect(calls.find(([c]) => c === "ai_run")![1]).toEqual({ task: "correct", text: "Una kasa bonita." });

    reply("Una casa bonita.");
    const result = await within(dialog).findByRole("region", { name: t.corrected });
    expect(result.textContent).toBe("Una casa bonita.");
    expect(within(dialog).getByRole("region", { name: t.original }).textContent).toBe("Una kasa bonita.");
    expect(within(dialog).getByRole("status").textContent).toBe(t.ready);
    await waitFor(() => expect(document.activeElement).toBe(result));
    expect(document.querySelector(".doc-text")!.textContent).toContain("Una kasa bonita.");
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => `${v.id}: ${v.nodes[0]?.html}`)).toEqual([]);

    await fireEvent.click(within(dialog).getByRole("button", { name: t.acceptCorrect }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: t.correctTitle })).toBeNull());
    const text = document.querySelector(".doc-text")!;
    expect(text.textContent).toContain("Una casa bonita.");
    expect(text.textContent).toContain("Segundo párrafo.");
    expect(text.querySelectorAll("p")).toHaveLength(2);

    // «Resumir» without a selection sends the whole text; «Descartar» changes nothing.
    await fireEvent.click(screen.getByRole("button", { name: t.summarize }));
    const summary = await screen.findByRole("dialog", { name: t.summaryTitle });
    expect(calls.filter(([c]) => c === "ai_run").at(-1)![1]).toEqual({
      task: "summarize",
      text: "Una casa bonita.\n\nSegundo párrafo.",
    });
    reply("Un resumen inventado.");
    await within(summary).findByRole("region", { name: t.summary });
    await fireEvent.click(within(summary).getByRole("button", { name: t.discard }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: t.summaryTitle })).toBeNull());
    expect(text.textContent).not.toContain("Un resumen inventado.");

    // Accepting a summary adds it as a new paragraph at the end.
    await fireEvent.click(screen.getByRole("button", { name: t.summarize }));
    const again = await screen.findByRole("dialog", { name: t.summaryTitle });
    reply("Un resumen inventado.");
    await fireEvent.click(await within(again).findByRole("button", { name: t.acceptSummary }));
    await waitFor(() => expect(text.querySelectorAll("p")).toHaveLength(3));
    expect(text.querySelectorAll("p")[2]!.textContent).toBe("Un resumen inventado.");

    await waitFor(() => expect(calls.some(([c]) => c === "odoc_save")).toBe(true), { timeout: 3000 });
    const saved = calls.filter(([c]) => c === "odoc_save").at(-1)![1]!;
    expect(saved.content).toContain("Una casa bonita.");
  });

  it("shows plain errors and lets the user try again", async () => {
    let fail = true;
    backend(ON, () => {
      if (fail) throw { code: "ai_unauthorized" };
      return "Una casa bonita.";
    });
    await openApuntes();
    await fireEvent.click(await screen.findByRole("button", { name: t.correct }));
    const dialog = await screen.findByRole("dialog", { name: t.correctTitle });
    expect((await within(dialog).findByText(es.errors.codes.ai_unauthorized)).closest("[role=alert]")).toBeTruthy();
    fail = false;
    await fireEvent.click(within(dialog).getByRole("button", { name: t.retry }));
    expect(await within(dialog).findByRole("button", { name: t.acceptCorrect })).toBeTruthy();
    await fireEvent.click(within(dialog).getByRole("button", { name: t.discard }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: t.correctTitle })).toBeNull());
    expect(document.querySelector(".doc-text")!.textContent).toContain("Una kasa bonita.");
  });
});
