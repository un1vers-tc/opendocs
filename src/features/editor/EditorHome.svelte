<!--
  «Word y Excel» tab (tasks 4.1, 5.1): new document, «Trabajo de clase», new
  spreadsheet, open a document or sheet or a Word / Excel / CSV / text / Markdown file, and
  the recent ones. Phones have no file dialog for them, so they list every
  document and sheet of the output folder («Todos mis documentos») instead of
  «Abrir documento u hoja…». Opening one shows the editor or the spreadsheet;
  «Volver a documentos» comes back here.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import {
    docFolder,
    forgetDoc,
    isSheetPath,
    openDocDialog,
    openRecentDoc,
    recentDocs,
    type DocFolder,
    type RecentDoc,
  } from "../../lib/api/odoc";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import ClassPaperDialog, { type ClassPaperInput } from "./ClassPaperDialog.svelte";
  import { importFile } from "./io";
  import { newSheet, parseSheet } from "../hoja/ohoja";
  import { importNotesText, importSheetFile, sheetImportKind } from "../hoja/io";
  import { classPaper, newDocument, parseOdoc, type OdocDocument } from "./odoc";
  import { takeUnsaved, type Unsaved } from "./unsaved";

  const t = es.editor;
  /**
   * The editor (TipTap) and the spreadsheet (HyperFormula) load only when a
   * document or a sheet is opened, so the app starts faster.
   */
  const loadScreen = () => import("./EditorScreen.svelte");
  const loadSheet = () => import("../hoja/SheetScreen.svelte");
  const stamp = new Intl.DateTimeFormat("es-ES", { dateStyle: "long", timeStyle: "short" });

  // A document left with unsaved changes (tab switch, lock) comes back first.
  let open = $state<Unsaved | null>(takeUnsaved());
  let recent = $state<RecentDoc[] | null>(null);
  /** Computers: the file dialog. Phones: the documents of the output folder. */
  let folder = $state<DocFolder>({ picker: true, docs: [] });
  let classOpen = $state(false);
  let importInput: HTMLInputElement | undefined = $state();
  /** What opening an .xlsx or .csv left out, shown by the sheet screen. */
  let sheetNotes = $state<string[]>([]);

  async function loadRecent(): Promise<void> {
    try {
      recent = await recentDocs();
    } catch {
      // Browser preview or locked app: no list.
      recent = [];
    }
    try {
      folder = await docFolder();
    } catch {
      folder = { picker: true, docs: [] };
    }
  }

  onMount(() => {
    void loadRecent();
  });

  function show(doc: OdocDocument, path: string | null): void {
    open = { kind: "doc", doc, path };
  }

  async function close(): Promise<void> {
    open = null;
    sheetNotes = [];
    await loadRecent();
    await tick();
    document.getElementById("editor-new")?.focus();
  }

  function startBlank(): void {
    show(newDocument(""), null);
  }

  function startSheet(): void {
    open = { kind: "sheet", doc: newSheet(""), path: null };
  }

  function startClass(input: ClassPaperInput): void {
    show(classPaper({ ...input, sections: t.classDialog.sections }), null);
  }

  function opened(content: string, path: string): void {
    if (isSheetPath(path)) {
      const sheet = parseSheet(content);
      open = { kind: "sheet", doc: sheet, path };
      announce(t.opened.replace("{t}", sheet.title || es.hoja.untitled));
      return;
    }
    const doc = parseOdoc(content);
    show(doc, path);
    announce(t.opened.replace("{t}", doc.title || t.untitled));
  }

  async function openPicked(): Promise<void> {
    try {
      const file = await openDocDialog();
      if (file) opened(file.content, file.path);
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  async function openRecent(entry: RecentDoc): Promise<void> {
    try {
      const file = await openRecentDoc(entry.path);
      opened(file.content, file.path);
    } catch (e) {
      announce(errorMessage(e), "error");
      await loadRecent();
    }
  }

  /** The file chosen in the system picker (works the same on the phone). */
  async function importOther(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    try {
      if (sheetImportKind(file.name)) {
        const { sheet, notes } = await importSheetFile(file);
        sheetNotes = importNotesText(notes);
        open = { kind: "sheet", doc: sheet, path: null };
        announce(t.opened.replace("{t}", sheet.title || es.hoja.untitled));
        return;
      }
      const imported = await importFile(file);
      const doc = newDocument(imported.title);
      doc.header = imported.header;
      doc.footer = imported.footer;
      doc.content = imported.content;
      show(doc, null);
      announce(t.opened.replace("{t}", imported.title || t.untitled));
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  /** «Hoja de cálculo» or «Documento» (shown with an icon; the words say it, not the icon). */
  const kindOf = (entry: RecentDoc): string => (isSheetPath(entry.path) ? es.hoja.kind : t.kindDoc);
  const untitled = (entry: RecentDoc): string => (isSheetPath(entry.path) ? es.hoja.untitled : t.untitled);

  async function forget(entry: RecentDoc): Promise<void> {
    try {
      await forgetDoc(entry.path);
      const index = recent?.indexOf(entry) ?? -1;
      await loadRecent();
      announce((folder.picker ? t.forgotten : t.forgottenPhone).replace("{t}", entry.title || untitled(entry)), "ok");
      await tick();
      // Focus the next entry, or the list heading when it is empty.
      const buttons = document.querySelectorAll<HTMLElement>(".recent .open-doc");
      (buttons[Math.min(index, buttons.length - 1)] ?? document.getElementById("editor-recent"))?.focus();
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }
</script>

{#if open?.kind === "sheet"}
  {#key open.doc.id}
    {#await loadSheet() then { default: SheetScreen }}
      <SheetScreen initial={open.doc} initialPath={open.path} notes={sheetNotes} onclose={close} />
    {/await}
  {/key}
{:else if open}
  {#key open.doc.id}
    {#await loadScreen() then { default: EditorScreen }}
      <EditorScreen initial={open.doc} initialPath={open.path} onclose={close} />
    {/await}
  {/key}
{:else}
  <section class="home" aria-labelledby="editor-title">
    <h2 id="editor-title">{t.title}</h2>
    <p class="muted">{t.intro}</p>

    <div class="start">
      <Button id="editor-new" variant="primary" icon="doc" onclick={startBlank}>{t.newDoc}</Button>
      <Button id="sheet-new" icon="sheet" onclick={startSheet} aria-describedby="sheet-new-hint">{t.newSheet}</Button>
      <Button icon="school" onclick={() => (classOpen = true)} aria-describedby="editor-class-hint">{t.classPaper}</Button>
      <p id="sheet-new-hint" class="hint">{t.newSheetHint}</p>
      <p id="editor-class-hint" class="hint">{t.classPaperHint}</p>
    </div>
    <div class="files">
      {#if folder.picker}
        <Button icon="open" onclick={openPicked}>{t.open}</Button>
      {/if}
      <Button icon="open" onclick={() => importInput?.click()}>{t.import}</Button>
      <input
        bind:this={importInput}
        type="file"
        hidden
        accept=".docx,.xlsx,.csv,.txt,.md,.markdown,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,text/csv,text/plain,text/markdown"
        onchange={importOther}
      />
    </div>

    <h3 id="editor-recent" tabindex="-1">{t.recent}</h3>
    {#if recent && recent.length === 0}
      <p class="muted">{t.recentEmpty}</p>
    {:else if recent}
      <ul class="recent">
        {#each recent as entry (entry.path)}
          <li>
            <span class="mark" aria-hidden="true"><Icon name={isSheetPath(entry.path) ? "sheet" : "doc"} size={1.375} /></span>
            <div class="doc">
              <button type="button" class="link-button open-doc" onclick={() => openRecent(entry)}>
                {entry.title || untitled(entry)}
              </button>
              <span class="when">{kindOf(entry)}. {t.openedAt.replace("{d}", stamp.format(entry.opened_ms))}</span>
              <span class="where">{entry.path}</span>
            </div>
            <button
              type="button"
              class="btn"
              aria-label={t.forgetLabel.replace("{t}", entry.title || untitled(entry))}
              onclick={() => forget(entry)}>{t.forget}</button
            >
          </li>
        {/each}
      </ul>
    {/if}

    {#if !folder.picker && folder.docs.length > 0}
      <h3 id="editor-all">{t.allDocs}</h3>
      <ul class="recent">
        {#each folder.docs as entry (entry.path)}
          <li>
            <span class="mark" aria-hidden="true"><Icon name={isSheetPath(entry.path) ? "sheet" : "doc"} size={1.375} /></span>
            <div class="doc">
              <button type="button" class="link-button" onclick={() => openRecent(entry)}>
                {entry.title || untitled(entry)}
              </button>
              <span class="when">{kindOf(entry)}. {t.changedAt.replace("{d}", stamp.format(entry.opened_ms))}</span>
            </div>
          </li>
        {/each}
      </ul>
    {/if}

  </section>
{/if}

<ClassPaperDialog bind:open={classOpen} mode="create" ondone={startClass} />

<style>
  .start {
    display: grid;
    grid-template-columns: 1.6fr 1fr 1fr;
    gap: 0.25rem 0.75rem;
    margin-bottom: var(--space-3);
  }
  .start :global(.btn) {
    min-height: 4rem;
    border-radius: 1.125rem;
    font-size: 1.125rem;
  }
  .start :global(.btn:not(.btn-primary)) {
    background: var(--bg);
  }
  .start :global(.btn:not(.btn-primary):hover) {
    background: var(--surface-3);
  }
  .start :global(.btn-primary) {
    font-size: 1.375rem;
    font-weight: 700;
  }
  .hint {
    margin: 0;
    padding: 0 var(--space-2);
    color: var(--text-muted);
    font-size: 0.9375rem;
    line-height: 1.35;
  }
  #sheet-new-hint {
    grid-column: 2;
  }
  .files {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  h3:focus {
    outline: none;
  }
  .recent {
    margin: 0 0 var(--space-4);
    padding: 0.375rem 0.875rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--bg);
    list-style: none;
  }
  .recent li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) 0.75rem;
    padding: 0.625rem 0;
  }
  .recent li + li {
    border-top: 1px solid var(--line);
  }
  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    border-radius: 50%;
    background: var(--surface-2);
    color: var(--primary-text);
  }
  .doc {
    display: flex;
    flex: 1 1 10rem;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
  }
  .recent .link-button {
    font-size: 1.125rem;
    font-weight: 700;
  }
  .when,
  .where {
    color: var(--text-muted);
    font-size: 0.9375rem;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }

  @media (max-width: 60rem) {
    .start {
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
      gap: 0.75rem;
    }
    .start :global(.btn-primary) {
      grid-column: 1 / -1;
      min-height: 4.25rem;
    }
    .start :global(.btn) {
      padding-inline: var(--space-2);
    }
    .hint,
    #sheet-new-hint {
      grid-column: 1 / -1;
      margin-top: -0.375rem;
    }
  }
</style>
