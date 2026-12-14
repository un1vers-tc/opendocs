import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import { getToasts } from "../../lib/ui/toast.svelte";
import EditorHome from "./EditorHome.svelte";

const FOLDER = "/datos/opendocx"; // invented
const doc = (title: string, ms: number) => ({ path: `${FOLDER}/${title}.odoc`, title, opened_ms: ms });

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
});
