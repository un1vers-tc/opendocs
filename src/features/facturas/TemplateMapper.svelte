<!--
  «Preparar una plantilla paso a paso» (task 5.11): the user opens an ordinary
  .docx, sees it (docx-preview), selects some text and picks the datum that
  goes there; a table row becomes the lines row. Everything can also be done
  without the preview: the paragraph list and the row list are the
  keyboard and screen-reader way (WCAG 2.1.1, 1.1.1). The same checks as a
  normal import run when the file is opened and when it is saved.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { importTemplate, type Imported } from "../../lib/api/templates";
  import type { CellChoice, RowInfo, TemplateMap } from "../../lib/export/mapping";
  import { templateMissing } from "../../lib/export/templateNeeds";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    /** The template was saved (or was already there). */
    onsaved: (imported: Imported) => void;
    oncancel: () => void;
  }
  let { onsaved, oncancel }: Props = $props();

  const t = es.facturas.templatesScreen;
  const m = t.map;
  const names = es.facturas.view.tagNames;
  const MAX_BYTES = 20 * 1024 * 1024;
  const uid = $props.id();
  /** Data placed with «Poner un dato»: the lines and their loop go in step 2. */
  const LINE_ONLY = new Set(["lineas", "con_irpf", "descripcion", "cantidad", "unidad", "precio", "importe"]);
  const FIELDS = Object.entries(t.tags).filter(([tag]) => !LINE_ONLY.has(tag));
  const CHOICES = Object.keys(m.choices) as CellChoice[];

  let fileInput: HTMLInputElement | undefined = $state();
  let fileError = $state<string | null>(null);
  let busy = $state(false);
  let map = $state.raw<TemplateMap | null>(null);
  /** Bumped after every change of `map` (it is not deeply reactive). */
  let version = $state(0);
  let previewBody: HTMLDivElement | undefined = $state();
  let previewStyles: HTMLDivElement | undefined = $state();
  let previewState = $state<"loading" | "ready" | "failed">("loading");
  let heading: HTMLElement | undefined = $state();

  let paragraph = $state("");
  let words = $state("");
  /** Offset of the preview selection; null once the user edits the fields. */
  let near = $state<number | null>(null);
  let field = $state("numero");
  let note = $state("");
  let errors = $state<Record<string, string>>({});

  let rowIndex = $state("");
  let choices = $state<CellChoice[]>([]);
  let removeEmpty = $state(true);
  let name = $state("");

  const paragraphs = $derived(version >= 0 && map ? map.paragraphs() : []);
  const rows = $derived(version >= 0 && map ? map.rows() : []);
  const missing = $derived(version >= 0 && map ? templateMissing(map.tags()) : []);
  const row = $derived(rows[Number(rowIndex)] as RowInfo | undefined);
  const describe = (list: string[]) =>
    new Intl.ListFormat("es", { type: "conjunction" }).format(list.map((tag) => names[tag] ?? `{${tag}}`));
  const short = (text: string) => {
    const one = text.replace(/\s+/g, " ").trim();
    return one === "" ? m.emptyParagraph : one.length > 70 ? `${one.slice(0, 69)}…` : one;
  };

  function paragraphLabel(index: number): string {
    const info = paragraphs[index];
    if (!info) return "";
    const text = short(info.text);
    if (!info.cell) return m.paragraphOption.replace("{n}", String(index + 1)).replace("{texto}", text);
    return m.paragraphInCell
      .replace("{n}", String(index + 1))
      .replace("{t}", String(info.cell.table))
      .replace("{f}", String(info.cell.row))
      .replace("{c}", String(info.cell.cell))
      .replace("{texto}", text);
  }

  /** Next datum to propose: the first required one still missing. */
  function nextField(): string {
    return missing.find((tag) => !LINE_ONLY.has(tag)) ?? field;
  }

  /** Cell choices guessed from the titles in the row above. */
  function guessChoices(index: number): void {
    void import("../../lib/export/mapping").then(({ guessChoice }) => {
      const current = rows[index];
      const above = rows[index - 1];
      choices = (current?.cells ?? []).map((_, i) =>
        above && above.table === current?.table ? guessChoice(above.cells[i] ?? "") : "keep",
      );
    });
  }

  async function renderPreview(): Promise<void> {
    if (!map || !previewBody || !previewStyles) return;
    previewState = "loading";
    try {
      const { renderAsync } = await import("docx-preview");
      previewBody.replaceChildren();
      previewStyles.replaceChildren();
      await renderAsync(new Blob([map.previewBytes() as BlobPart]), previewBody, previewStyles, {
        className: "odx-docx",
        inWrapper: true,
        breakPages: true,
        ignoreLastRenderedPageBreak: true,
        renderComments: false,
        renderChanges: false,
        renderAltChunks: false,
        useBase64URL: true,
      });
      previewState = "ready";
    } catch {
      previewState = "failed";
    }
  }

  $effect(() => {
    if (version >= 0 && map && previewBody) void renderPreview();
  });

  async function openFile(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const file = fileInput?.files?.[0];
    fileError = null;
    if (!file) fileError = t.fileRequired;
    else if (file.size > MAX_BYTES) fileError = fieldMessage("template_file", "too_big");
    if (fileError || !file) {
      fileInput?.focus();
      return;
    }
    busy = true;
    try {
      const [{ prepareTemplate, TemplateFileError }, { TemplateMap }] = await Promise.all([
        import("../../lib/export/template"),
        import("../../lib/export/mapping"),
      ]);
      let bytes: Uint8Array;
      try {
        bytes = prepareTemplate(new Uint8Array(await file.arrayBuffer())).bytes;
      } catch (error) {
        if (!(error instanceof TemplateFileError)) throw error;
        fileError =
          error.code === "syntax"
            ? error.tags.length > 0
              ? t.problems.syntax.replace("{lista}", error.tags.join(", "))
              : t.problems.syntaxNoList
            : t.problems[error.code];
        fileInput?.focus();
        return;
      }
      map = new TemplateMap(bytes);
      version++;
      name = file.name.replace(/\.(docx|dotx)$/i, "");
      paragraph = paragraphs.length > 0 ? "0" : "";
      const firstBody = rows.findIndex((r, i) => i > 0 && rows[i - 1]?.table === r.table);
      rowIndex = rows.length > 0 ? String(Math.max(firstBody, 0)) : "";
      if (rows.length > 0) guessChoices(Number(rowIndex));
      field = nextField();
      await tick();
      heading?.focus();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  /** Text of an element range as the model counts it. */
  function rangeText(range: Range): string {
    return range.toString().replace(/ /g, "\t").replace(/\r\n?/g, "\n");
  }

  /** Fills «Párrafo» and «Texto que se cambia» from the selection in the preview. */
  function readSelection(): void {
    const selection = window.getSelection();
    if (!selection || selection.rangeCount === 0 || !previewBody) return;
    const range = selection.getRangeAt(0);
    if (!previewBody.contains(range.commonAncestorContainer)) return;
    const elementOf = (node: Node) => (node.nodeType === 1 ? (node as Element) : node.parentElement);
    const start = elementOf(range.startContainer)?.closest("p");
    const end = elementOf(range.endContainer)?.closest("p");
    if (!start || start !== end) {
      note = m.selectionMulti;
      return;
    }
    const mark =
      start.querySelector<HTMLElement>(':scope > span[id^="odx_p_"]') ??
      start.querySelector<HTMLElement>('span[id^="odx_p_"]');
    if (!mark) {
      note = m.selectionOutside;
      return;
    }
    const index = Number(mark.id.slice("odx_p_".length));
    const before = document.createRange();
    before.setStart(start, 0);
    before.setEnd(range.startContainer, range.startOffset);
    const selected = rangeText(range);
    const lead = selected.length - selected.trimStart().length;
    paragraph = String(index);
    words = selected.trim();
    near = rangeText(before).length + lead;
    errors = {};
    note = (words ? m.selected.replace("{texto}", short(words)) : m.selectedPlace).replace("{n}", String(index + 1));
  }

  function place(): void {
    if (!map || busy) return;
    const index = Number(paragraph);
    const info = paragraphs[index];
    errors = {};
    if (paragraph === "" || !info) {
      errors = { paragraph: fieldMessage("paragraph", "required") };
      return;
    }
    void import("../../lib/export/mapping").then(({ locate, MappingError }) => {
      if (!map) return;
      const spot = locate(info.text, words, near ?? (words === "" ? info.text.length : 0));
      if (!spot) {
        errors = { words: m.wordsNotFound };
        return;
      }
      try {
        map.insertTag(index, spot.start, spot.end, field);
      } catch (error) {
        if (!(error instanceof MappingError)) throw error;
        errors = { words: m.rangeError };
        return;
      }
      version++;
      announce(m.placed.replace("{dato}", `{${field}}`).replace("{n}", String(index + 1)), "ok");
      words = "";
      near = null;
      note = "";
      field = nextField();
    });
  }

  function useRow(): void {
    if (!map || !row) return;
    void import("../../lib/export/mapping").then(({ MappingError }) => {
      if (!map || !row) return;
      try {
        map.setLoopRow(row.index, choices, removeEmpty);
      } catch (error) {
        if (!(error instanceof MappingError)) throw error;
        errors = { row: error.code === "loop_exists" ? m.loopExists : m.rangeError };
        return;
      }
      errors = {};
      version++;
      announce(m.rowDone.replace("{f}", String(row.row)).replace("{t}", String(row.table)), "ok");
    });
  }

  function undo(): void {
    if (!map?.canUndo) return;
    map.undo();
    version++;
    announce(m.undone, "ok");
  }

  async function save(): Promise<void> {
    if (!map || busy) return;
    if (!name.trim()) {
      errors = { template_name: fieldMessage("template_name", "required") };
      await tick();
      document.getElementById(`${uid}-name`)?.querySelector("input")?.focus();
      return;
    }
    busy = true;
    try {
      const { prepareTemplate, TemplateFileError } = await import("../../lib/export/template");
      let prepared;
      try {
        prepared = prepareTemplate(map.bytes());
      } catch (error) {
        if (!(error instanceof TemplateFileError)) throw error;
        announce(error.code === "syntax" ? t.problems.syntaxNoList : t.problems[error.code], "error");
        return;
      }
      onsaved(await importTemplate(name, prepared.bytes, prepared.tags, prepared.style));
    } catch (error) {
      const e = toApiError(error);
      if (e.code === "invalid" && e.field === "template_name" && e.reason) {
        errors = { template_name: fieldMessage(e.field, e.reason) };
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = false;
    }
  }

  /** Links in the preview must not open: the preview is for choosing text. */
  function stopLinks(event: MouseEvent): void {
    if ((event.target as Element | null)?.closest("a")) event.preventDefault();
  }
</script>

<h2 tabindex="-1">{m.title}</h2>
<p>{m.intro}</p>

{#if !map}
  <form onsubmit={openFile} novalidate>
    <Field label={m.file} hint={m.fileHint} required error={fileError}>
      {#snippet children(control)}
        <input
          bind:this={fileInput}
          id={control.id}
          type="file"
          class="control"
          accept=".docx,.dotx,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.wordprocessingml.template"
          aria-describedby={control.describedby}
          aria-invalid={control.invalid || undefined}
          required
        />
      {/snippet}
    </Field>
    <div class="actions">
      <Button type="submit" variant="primary" big {busy}>{m.open}</Button>
      <Button onclick={oncancel}>{m.cancel}</Button>
    </div>
  </form>
{:else}
  <section aria-labelledby="{uid}-preview-title">
    <h3 id="{uid}-preview-title" bind:this={heading} tabindex="-1">{m.previewTitle}</h3>
    <p id="{uid}-preview-help">{m.previewHelp}</p>
    {#if previewState !== "ready"}
      <p class="muted" role="status">{previewState === "loading" ? m.previewLoading : m.previewFailed}</p>
    {/if}
    <!-- Scrollable, so it can be reached and scrolled with the keyboard (WCAG 2.1.1). -->
    <!-- Selecting text only fills the fields below, which do the same from the keyboard. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="preview"
      role="region"
      aria-label={m.previewLabel}
      aria-describedby="{uid}-preview-help"
      tabindex="0"
      onpointerup={readSelection}
      onkeyup={readSelection}
      onclickcapture={stopLinks}
    >
      <div bind:this={previewStyles}></div>
      <div bind:this={previewBody} lang="es"></div>
    </div>
    <p class="note" role="status">{note}</p>
  </section>

  <section aria-labelledby="{uid}-pick">
    <h3 id="{uid}-pick">{m.pickTitle}</h3>
    <Field label={m.paragraph} hint={m.paragraphHint} required error={errors.paragraph || null}>
      {#snippet children(control)}
        <select
          id={control.id}
          class="control wide"
          aria-describedby={control.describedby}
          aria-invalid={control.invalid || undefined}
          bind:value={paragraph}
          onchange={() => (near = null)}
        >
          {#each paragraphs as info (info.index)}
            <option value={String(info.index)}>{paragraphLabel(info.index)}</option>
          {/each}
        </select>
      {/snippet}
    </Field>
    <Field
      label={m.words}
      hint={m.wordsHint}
      autocomplete="off"
      bind:value={words}
      oninput={() => (near = null)}
      error={errors.words || null}
    />
    <Field label={m.field} hint={m.fieldHint} required>
      {#snippet children(control)}
        <select id={control.id} class="control wide" aria-describedby={control.describedby} bind:value={field}>
          {#each FIELDS as [tag, meaning] (tag)}
            <option value={tag}>{`{${tag}}`} · {meaning}</option>
          {/each}
        </select>
      {/snippet}
    </Field>
    <Button variant="primary" big {busy} onclick={place}>{m.place}</Button>
  </section>

  <section aria-labelledby="{uid}-row">
    <h3 id="{uid}-row">{m.rowTitle}</h3>
    {#if rows.length === 0}
      <p>{m.noTables}</p>
    {:else}
      <p>{m.rowHelp}</p>
      <Field label={m.row} required error={errors.row || null}>
        {#snippet children(control)}
          <select
            id={control.id}
            class="control wide"
            aria-describedby={control.describedby}
            aria-invalid={control.invalid || undefined}
            bind:value={rowIndex}
            onchange={() => guessChoices(Number(rowIndex))}
          >
            {#each rows as info (info.index)}
              <option value={String(info.index)}>
                {m.rowOption
                  .replace("{t}", String(info.table))
                  .replace("{f}", String(info.row))
                  .replace("{texto}", short(info.cells.join(" | ")))}
              </option>
            {/each}
          </select>
        {/snippet}
      </Field>
      {#if row}
        <fieldset class="cells">
          <legend>{m.rowOption.replace("{t}", String(row.table)).replace("{f}", String(row.row)).replace("{texto}", "")}</legend>
          {#each row.cells as text, i (i)}
            <label class="cell">
              {m.cell.replace("{n}", String(i + 1)).replace("{texto}", short(text))}
              <select class="control" bind:value={choices[i]}>
                {#each CHOICES as choice (choice)}
                  <option value={choice}>{m.choices[choice]}</option>
                {/each}
              </select>
            </label>
          {/each}
          <label class="check">
            <input type="checkbox" bind:checked={removeEmpty} />
            {m.removeEmpty}
          </label>
        </fieldset>
        <Button variant="primary" big {busy} onclick={useRow}>{m.useRow}</Button>
      {/if}
    {/if}
  </section>

  <section aria-labelledby="{uid}-still" class="still">
    <h3 id="{uid}-still">{m.stillTitle}</h3>
    {#if missing.length === 0}
      <p><span aria-hidden="true">✔</span> {m.nothingMissing}</p>
    {:else}
      <p><Icon name="warn" /> {m.stillMissing} {describe(missing)}.</p>
    {/if}
    <Button {busy} aria-disabled={!map.canUndo || undefined} onclick={undo}>{m.undo}</Button>
  </section>

  <section aria-labelledby="{uid}-save">
    <h3 id="{uid}-save">{m.saveTitle}</h3>
    <div id="{uid}-name">
      <Field
        label={t.name}
        hint={t.nameHint}
        autocomplete="off"
        maxlength={80}
        required
        bind:value={name}
        error={errors.template_name || null}
      />
    </div>
    <div class="actions">
      <Button variant="primary" big {busy} onclick={save}>{m.save}</Button>
      <Button onclick={oncancel}>{m.cancel}</Button>
    </div>
  </section>
{/if}

<style>
  section {
    margin-top: var(--space-4);
  }
  .control {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    color: inherit;
    font: inherit;
  }
  .wide {
    width: 100%;
    max-width: 40rem;
  }
  .preview {
    max-height: 70vh;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: #fff;
    color: #000;
  }
  .preview:focus-visible {
    outline: 3px solid var(--focus, var(--primary));
    outline-offset: 2px;
  }
  .note {
    min-height: 1.5em;
    font-weight: 600;
  }
  .cells {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3);
    margin: 0 0 var(--space-3);
    max-width: 40rem;
  }
  .cells legend {
    font-weight: 700;
  }
  .cell {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-weight: 600;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    cursor: pointer;
  }
  .check input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--primary);
  }
  .still {
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
