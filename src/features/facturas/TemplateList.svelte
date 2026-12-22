<!--
  «Plantillas de Word»: import a pre-tagged .docx, see what it is missing,
  choose the one used by «Guardar con mi plantilla», save templates as .dotx
  and read the list of tags (docs/PLANTILLAS.md).
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { readBlob } from "../../lib/api/files";
  import { saveTemplateFile } from "../../lib/api/portable";
  import {
    deleteTemplate,
    exportDotx,
    importTemplate,
    listTemplates,
    setDefaultTemplate,
    type Imported,
    type TagReport,
    type Template,
  } from "../../lib/api/templates";
  import { savedMessage } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import TemplateMapper from "./TemplateMapper.svelte";

  const f = es.facturas;
  const t = f.templatesScreen;
  const MAX_BYTES = 20 * 1024 * 1024;
  /** A template file holds the .docx in base64 (see opendocxFile.ts). */
  const MAX_FILE_BYTES = 30 * 1024 * 1024;
  const columns: Column[] = [
    { key: "name", label: t.columns.name },
    { key: "use", label: t.columns.use },
    { key: "actions", label: t.columns.actions },
  ];
  const tagRows = Object.entries(t.tags).map(([tag, meaning]) => ({ id: tag, tag, meaning }));
  const tagColumns: Column[] = [
    { key: "tag", label: t.tagsColumns.tag },
    { key: "meaning", label: t.tagsColumns.meaning },
  ];

  let templates = $state<Template[]>([]);
  let name = $state("");
  let file = $state<File | null>(null);
  let fileInput: HTMLInputElement | undefined = $state();
  let form: HTMLFormElement | undefined = $state();
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let result = $state<{ name: string; report: TagReport } | null>(null);
  let resultHeading: HTMLElement | undefined = $state();
  let removing = $state<Template | null>(null);
  let confirmOpen = $state(false);
  /** «Preparar una plantilla paso a paso» is open. */
  let mapping = $state(false);

  const imported = $derived(templates.filter((template) => template.kind === "docx_import"));
  const named = (text: string, value: string) => text.replace("{nombre}", value);
  const braces = (tags: string[]) => tags.map((tag) => `{${tag}}`).join(", ");

  async function load(): Promise<void> {
    try {
      templates = await listTemplates();
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }
  onMount(load);

  async function run(action: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  function pick(): void {
    file = fileInput?.files?.[0] ?? null;
    errors = { ...errors, template_file: "" };
    if (file && !name.trim()) name = file.name.replace(/(\.opendocx)?\.(docx|dotx|json)$/i, "");
  }

  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const first = (["template_file", "template_name"] as const).find((field) => found[field]);
    if (!first) return false;
    await tick();
    form?.querySelector<HTMLElement>(`[name="${first}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const found: Record<string, string> = {};
    const isFile = !!file && /\.json$/i.test(file.name);
    if (!file) found.template_file = t.fileRequired;
    else if (file.size > (isFile ? MAX_FILE_BYTES : MAX_BYTES)) found.template_file = fieldMessage("template_file", "too_big");
    if (!name.trim()) found.template_name = fieldMessage("template_name", "required");
    if ((await report(found)) || !file) return;
    busy = true;
    try {
      const { prepareTemplate, TemplateFileError } = await import("../../lib/export/template");
      let docx: Uint8Array = new Uint8Array(await file.arrayBuffer());
      if (isFile) {
        // A template file from another opendocx: its .docx passes the same checks.
        const { OpendocxFileError, fileKind, readTemplateFile } = await import("../../lib/export/opendocxFile");
        try {
          if (fileKind(docx) === "document") {
            await report({ template_file: t.fileProblems.is_document });
            return;
          }
          docx = readTemplateFile(docx).docx;
        } catch (error) {
          if (!(error instanceof OpendocxFileError)) throw error;
          await report({ template_file: t.fileProblems[error.code] });
          return;
        }
      }
      let prepared;
      try {
        prepared = prepareTemplate(docx);
      } catch (error) {
        if (!(error instanceof TemplateFileError)) throw error;
        const message =
          error.code === "syntax"
            ? error.tags.length > 0
              ? t.problems.syntax.replace("{lista}", error.tags.join(", "))
              : t.problems.syntaxNoList
            : t.problems[error.code];
        await report({ template_file: message });
        return;
      }
      await showResult(await importTemplate(name, prepared.bytes, prepared.tags, prepared.style));
      name = "";
      file = null;
      if (fileInput) fileInput.value = "";
    } catch (error) {
      const e = toApiError(error);
      if (e.code === "invalid" && e.field && e.reason) {
        await report({ [e.field]: fieldMessage(e.field, e.reason) });
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = false;
    }
  }

  /** Shows what an import (or the step-by-step mapping) gave, and moves focus to it. */
  async function showResult(done: Imported): Promise<void> {
    const { missing, unknown, misplaced } = done.report;
    const clean = missing.length + unknown.length + misplaced.length === 0;
    result = { name: done.template.name, report: done.report };
    const message = done.already_present ? t.alreadyPresent : clean ? t.imported : t.importedWithNotes;
    announce(named(message, done.template.name), "ok");
    mapping = false;
    await load();
    await tick();
    resultHeading?.focus();
  }

  async function closeMapper(): Promise<void> {
    mapping = false;
    await tick();
    document.getElementById("templates-map-open")?.focus();
  }

  /** The file saved last, with its «Abrir» and «Enviar» buttons. */
  let saved = $state<{ path: string; at: "list" | "example" } | null>(null);
  const phone = isPhone();
  function showSaved(path: string, text: string, at: "list" | "example" = "list"): void {
    saved = { path, at };
    announce(savedMessage(text, path, phone), "ok");
  }

  const saveFile = (template: Template) =>
    run(async () => {
      if (!template.tagged_blob) return;
      const { buildTemplateFile } = await import("../../lib/export/opendocxFile");
      const docx = await readBlob(template.tagged_blob);
      const bytes = buildTemplateFile({ name: template.name, tags: template.tags ?? [], style: template.style }, docx);
      showSaved(await saveTemplateFile(template.id, bytes), t.fileSaved);
    });

  const useTemplate = (template: Template) =>
    run(async () => {
      await setDefaultTemplate(template.id);
      await load();
      announce(named(t.defaultSet, template.name), "ok");
    });

  const saveDotx = (template: Template | null) =>
    run(async () => {
      const { toDotx } = await import("../../lib/export/template");
      let docx: Uint8Array;
      if (template?.tagged_blob) {
        docx = await readBlob(template.tagged_blob);
      } else {
        const { buildExampleTemplate } = await import("../../lib/export/exampleTemplate");
        docx = await buildExampleTemplate();
      }
      showSaved(await exportDotx(template?.id ?? null, toDotx(docx)), t.dotxSaved, template ? "list" : "example");
    });

  function askRemove(template: Template): void {
    removing = template;
    confirmOpen = true;
  }

  const remove = () =>
    run(async () => {
      if (!removing) return;
      await deleteTemplate(removing.id);
      confirmOpen = false;
      removing = null;
      await load();
      announce(t.removed, "ok");
    });
</script>

{#if mapping}
  <TemplateMapper onsaved={showResult} oncancel={closeMapper} />
{:else}
<h2 tabindex="-1">{f.templates}</h2>
<p>{t.intro}</p>

<section aria-labelledby="templates-import">
  <h3 id="templates-import">{t.importTitle}</h3>
  <form bind:this={form} onsubmit={submit} novalidate>
    <Field label={t.file} hint={t.fileHint} required error={errors.template_file || null}>
      {#snippet children(control)}
        <input
          bind:this={fileInput}
          id={control.id}
          name="template_file"
          type="file"
          class="control file"
          accept=".docx,.dotx,.json,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.wordprocessingml.template,application/json"
          aria-describedby={control.describedby}
          aria-invalid={control.invalid || undefined}
          required
          onchange={pick}
        />
      {/snippet}
    </Field>
    <Field
      label={t.name}
      name="template_name"
      hint={t.nameHint}
      autocomplete="off"
      maxlength={80}
      required
      bind:value={name}
      error={errors.template_name || null}
    />
    <Button type="submit" variant="primary" big {busy}>{t.import}</Button>
  </form>
</section>

<section aria-labelledby="templates-map">
  <h3 id="templates-map">{t.map.title}</h3>
  <p>{t.map.intro}</p>
  <Button id="templates-map-open" big {busy} onclick={() => (mapping = true)}>{t.map.start}</Button>
</section>

{#if result}
  {@const r = result.report}
  <section aria-labelledby="templates-result" class="result">
    <h3 id="templates-result" bind:this={resultHeading} tabindex="-1">{named(t.reportTitle, result.name)}</h3>
    {#if r.missing.length + r.unknown.length + r.misplaced.length === 0}
      <p><span aria-hidden="true">✔</span> {t.allGood}</p>
    {:else}
      {#if r.missing.length > 0}
        <p><span aria-hidden="true">⚠</span> {t.missing}</p>
        <p class="tags">{braces(r.missing)}</p>
      {/if}
      {#if r.unknown.length > 0}
        <p><span aria-hidden="true">⚠</span> {t.unknown}</p>
        <p class="tags">{braces(r.unknown)}</p>
      {/if}
      {#if r.misplaced.length > 0}
        <p><span aria-hidden="true">⚠</span> {t.misplaced}</p>
        <p class="tags">{braces(r.misplaced)}</p>
      {/if}
      <p>{t.fixHint}</p>
    {/if}
  </section>
{/if}

<!-- No landmark name here: the table region inside already has it. -->
<section>
  <h3 id="templates-list">{t.listTitle}</h3>
  <Table caption={t.listTitle} hideCaption {columns} rows={imported} empty={t.empty}>
    {#snippet cell(template, column)}
      {#if column.key === "name"}
        {template.name}
        {#if template.missing.length > 0}
          <span class="lacks"><span aria-hidden="true">⚠</span> {t.lacksData}</span>
        {/if}
      {:else if column.key === "use"}
        {#if template.is_default}
          <span class="in-use"><span aria-hidden="true">✔</span> {t.inUse}</span>
        {:else}
          <Button {busy} aria-label={named(t.useThisLabel, template.name)} onclick={() => useTemplate(template)}>
            {t.useThis}
          </Button>
        {/if}
      {:else}
        <div class="row-actions">
          <Button {busy} aria-label={named(t.saveDotxLabel, template.name)} onclick={() => saveDotx(template)}>
            {t.saveDotx}
          </Button>
          <Button {busy} aria-label={named(t.saveFileLabel, template.name)} onclick={() => saveFile(template)}>
            {t.saveFile}
          </Button>
          <Button
            variant="danger"
            {busy}
            aria-label={named(t.removeLabel, template.name)}
            onclick={() => askRemove(template)}
          >
            {t.remove}
          </Button>
        </div>
      {/if}
    {/snippet}
  </Table>
  {#if saved?.at === "list"}<SavedFile path={saved.path} {phone} />{/if}
</section>

<section aria-labelledby="templates-example">
  <h3 id="templates-example">{t.exampleTitle}</h3>
  <p>{t.exampleText}</p>
  <Button {busy} onclick={() => saveDotx(null)}>{t.exampleButton}</Button>
  {#if saved?.at === "example"}<SavedFile path={saved.path} {phone} />{/if}
</section>

<!-- No landmark name here: the table region inside already has it. -->
<section>
  <h3 id="templates-tags">{t.tagsTitle}</h3>
  <p>{t.tagsLoop}</p>
  <p>{t.tagsSection}</p>
  <p>{t.tagsLogo}</p>
  <Table caption={t.tagsTitle} hideCaption columns={tagColumns} rows={tagRows}>
    {#snippet cell(row, column)}
      {#if column.key === "tag"}
        <code>{`{${row.tag}}`}</code>
      {:else}
        {row.meaning}
      {/if}
    {/snippet}
  </Table>
</section>

{/if}

<Dialog bind:open={confirmOpen} title={t.remove} onclose={() => (removing = null)}>
  <p>{removing ? named(t.confirmRemove, removing.name) : ""}</p>
  {#snippet actions()}
    <Button variant="danger" {busy} onclick={remove}>{f.clientsScreen.confirmYes}</Button>
    <!-- The safe choice gets the focus, so Enter does not delete (WCAG 3.3.4). -->
    <!-- svelte-ignore a11y_autofocus -->
    <Button autofocus onclick={() => (confirmOpen = false)}>{f.clientsScreen.confirmNo}</Button>
  {/snippet}
</Dialog>

<style>
  section {
    margin-top: var(--space-4);
  }
  .file {
    min-height: var(--target);
  }
  .result {
    padding: var(--space-3);
    border: 2px solid var(--border);
    border-radius: var(--radius);
  }
  .tags {
    font-family: monospace;
    font-size: 1rem;
    overflow-wrap: anywhere;
  }
  .in-use {
    font-weight: 600;
  }
  .lacks {
    display: block;
    color: var(--warn);
    font-weight: 600;
  }
  .row-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
