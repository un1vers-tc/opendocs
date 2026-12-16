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
      <Button id="editor-new" variant="primary" big onclick={startBlank}>
        <span aria-hidden="true">➕</span>
        {t.newDoc}
      </Button>
      <div class="with-hint">
        <Button big onclick={() => (classOpen = true)} aria-describedby="editor-class-hint">
          <span aria-hidden="true">🎓</span>
          {t.classPaper}
        </Button>
        <p id="editor-class-hint" class="muted">{t.classPaperHint}</p>
      </div>
      <div class="with-hint">
        <Button id="sheet-new" big onclick={startSheet} aria-describedby="sheet-new-hint">
          <span aria-hidden="true">➕</span>
          {t.newSheet}
        </Button>
        <p id="sheet-new-hint" class="muted">{t.newSheetHint}</p>
      </div>
    </div>
    <div class="files">
      {#if folder.picker}
        <Button onclick={openPicked}>{t.open}</Button>
      {/if}
      <Button onclick={() => importInput?.click()}>{t.import}</Button>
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
            <div class="doc">
              <button type="button" class="link-button open-doc" onclick={() => openRecent(entry)}>
                {entry.title || untitled(entry)}
              </button>
              <span class="kind"><span aria-hidden="true">{isSheetPath(entry.path) ? "📊" : "📄"}</span> {kindOf(entry)}</span>
              <span class="muted when">{t.openedAt.replace("{d}", stamp.format(entry.opened_ms))}</span>
              <span class="muted where">{entry.path}</span>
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
            <div class="doc">
              <button type="button" class="link-button" onclick={() => openRecent(entry)}>
                {entry.title || untitled(entry)}
              </button>
              <span class="kind"><span aria-hidden="true">{isSheetPath(entry.path) ? "📊" : "📄"}</span> {kindOf(entry)}</span>
              <span class="muted when">{t.changedAt.replace("{d}", stamp.format(entry.opened_ms))}</span>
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
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }
  .with-hint {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-width: 24rem;
  }
  .with-hint p {
    margin: 0;
    font-size: 0.9375rem;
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
    list-style: none;
    margin: 0 0 var(--space-4);
    padding: 0;
  }
  .recent li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .doc {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .recent .link-button {
    font-size: 1.125rem;
  }
  .when,
  .where {
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }
  .kind {
    font-size: 0.875rem;
    font-weight: 600;
  }
</style>
