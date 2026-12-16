/** Imported Word templates (src-tauri/src/templates.rs, crates/core/src/templates.rs). */
import { call } from "./client";
import type { DocFont } from "./types";

/** Colour and font of an imported template, used by its PDF. */
export interface TemplateStyle {
  accent?: string | null;
  font?: DocFont | null;
}

export interface Template {
  id: string;
  name: string;
  kind: "builtin" | "docx_import";
  source_blob: string | null;
  tagged_blob: string | null;
  /** The Word template used by «Guardar con mi plantilla». */
  is_default: boolean;
  /** Tag paths found at import; null if imported before they were kept. */
  tags: string[] | null;
  /** Required data the template does not show. */
  missing: string[];
  style: TemplateStyle;
}

/** Tag names (without braces) that need the user's attention. */
export interface TagReport {
  /** Data an invoice must show that the template does not have. */
  missing: string[];
  /** Tags opendocx does not know: they stay empty. */
  unknown: string[];
  /** Line tags outside `{#lineas}…{/lineas}`: they stay empty. */
  misplaced: string[];
}

export interface Imported {
  template: Template;
  report: TagReport;
  /** The same file was already a template with this name: nothing was added. */
  already_present: boolean;
}

export const listTemplates = () => call<Template[]>("list_templates");

/** Stores a checked template (`bytes`, `tags` and `style` from `prepareTemplate`). */
export const importTemplate = (name: string, bytes: Uint8Array, tags: string[], style: TemplateStyle) =>
  call<Imported>("import_template", { name, bytes: Array.from(bytes), tags, style });

export const setDefaultTemplate = (id: string) => call<Template>("set_default_template", { id });
export const deleteTemplate = (id: string) => call<void>("delete_template", { id });

/** Saves a .dotx in the output folder; `id` null for the example template. */
export const exportDotx = (id: string | null, bytes: Uint8Array) =>
  call<string>("export_dotx", { id, bytes: Array.from(bytes) });
