import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import PizZip from "pizzip";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Template } from "../../lib/api/templates";
import { buildExampleTemplate } from "../../lib/export/exampleTemplate";
import { es } from "../../lib/i18n/es";
import TemplateList from "./TemplateList.svelte";

const t = es.facturas.templatesScreen;
type Calls = [string, Record<string, unknown> | undefined][];

const stored = (id: string, name: string, is_default: boolean): Template => ({
  id,
  name,
  kind: "docx_import",
  source_blob: "a".repeat(64),
  tagged_blob: "a".repeat(64),
  is_default,
  tags: [],
  missing: [],
  style: {},
});

function backend(templates: Template[]): Calls {
  const calls: Calls = [];
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "list_templates":
        return templates;
      case "import_template": {
        const template = stored("t-new", args.name as string, templates.length === 0);
        templates = [...templates, template];
        return {
          template,
          report: { missing: ["texto_legal"], unknown: ["color_favorito"], misplaced: [] },
          already_present: false,
        };
      }
      case "set_default_template":
        templates = templates.map((tpl) => ({ ...tpl, is_default: tpl.id === args.id }));
        return templates.find((tpl) => tpl.id === args.id);
      case "export_dotx":
        return "Documentos/opendocx/Plantilla de opendocx.dotx";
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

function choose(input: HTMLElement, file: File): Promise<boolean> {
  Object.defineProperty(input, "files", { value: [file], configurable: true });
  return fireEvent.change(input);
}

describe("Word templates screen", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("imports a tagged .docx and explains what it is missing", async () => {
    const calls = backend([]);
    render(TemplateList);
    await screen.findByText(t.empty);
    const bytes = await buildExampleTemplate();
    await choose(screen.getByLabelText(new RegExp(t.file.replace(/[()]/g, "\\$&"))), new File([bytes as BlobPart], "Mi plantilla.docx"));
    expect((screen.getByLabelText(new RegExp(t.name)) as HTMLInputElement).value).toBe("Mi plantilla");
    await fireEvent.click(screen.getByRole("button", { name: t.import }));

    const heading = await screen.findByRole("heading", { name: t.reportTitle.replace("{nombre}", "Mi plantilla") });
    await waitFor(() => expect(document.activeElement).toBe(heading));
    const result = within(heading.closest("section") as HTMLElement);
    expect(result.getByText("{texto_legal}")).toBeTruthy();
    expect(result.getByText("{color_favorito}")).toBeTruthy();
    expect(result.getByText(t.fixHint)).toBeTruthy();
    const args = calls.find(([c]) => c === "import_template")?.[1] as { name: string; tags: string[]; bytes: number[] };
    expect(args.name).toBe("Mi plantilla");
    expect(args.tags).toEqual(expect.arrayContaining(["numero", "lineas.descripcion"]));
    expect(args.bytes.slice(0, 2)).toEqual([0x50, 0x4b]);
    expect(await screen.findByText(t.inUse)).toBeTruthy();

    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("says in plain words when the file is not a Word document", async () => {
    const calls = backend([]);
    render(TemplateList);
    await screen.findByText(t.empty);
    const input = screen.getByLabelText(new RegExp(t.file.replace(/[()]/g, "\\$&")));
    await choose(input, new File(["%PDF-1.7 inventado"], "factura.pdf"));
    await fireEvent.click(screen.getByRole("button", { name: t.import }));
    expect(await screen.findByText(t.problems.not_docx)).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(input));
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(calls.map(([c]) => c)).not.toContain("import_template");
  });

  it("chooses the template in use and saves the example as .dotx", async () => {
    const calls = backend([stored("t1", "Clásica", true), stored("t2", "Con logotipo", false)]);
    render(TemplateList);
    await fireEvent.click(await screen.findByRole("button", { name: t.useThisLabel.replace("{nombre}", "Con logotipo") }));
    await waitFor(() => expect(calls).toContainEqual(["set_default_template", { id: "t2" }]));

    const example = screen.getByRole("button", { name: t.exampleButton });
    await waitFor(() => expect(example.getAttribute("aria-busy")).toBeNull());
    await fireEvent.click(example);
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("export_dotx"));
    const args = calls.find(([c]) => c === "export_dotx")?.[1] as { id: string | null; bytes: number[] };
    expect(args.id).toBeNull();
    const types = new PizZip(new Uint8Array(args.bytes)).file("[Content_Types].xml")?.asText();
    expect(types).toContain("wordprocessingml.template.main+xml");
  });
});
