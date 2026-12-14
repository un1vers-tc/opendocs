<!--
  Document editor (tasks 4.2–4.7, 4.11): title, ribbon, the page (A4 width,
  page-break guides, header and footer), find/replace and spelling panels,
  and a status bar with «Guardado» and the word count. Autosave runs 1.5 s
  after the last change; Esc inside the text goes back to the ribbon.
-->
<script lang="ts">
  import { Editor } from "@tiptap/core";
  import { onMount, untrack } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { backupDoc, createDoc, saveDoc, saveDocAs } from "../../lib/api/odoc";
  import { spellCheck } from "../../lib/api/spell";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { createAutosave, type SaveStatus } from "./autosave";
  import BackupsDialog from "./BackupsDialog.svelte";
  import ClassPaperDialog, { type ClassPaperInput } from "./ClassPaperDialog.svelte";
  import FindBar from "./FindBar.svelte";
  import ImageDialog from "./ImageDialog.svelte";
  import * as io from "./io";
  import LinkDialog from "./LinkDialog.svelte";
  import {
    CLASS_FOOTER,
    CLASS_STYLE,
    MARGIN_PRESETS,
    ODOC_FORMAT,
    PAGE_FIELD,
    PAGES_FIELD,
    ODOC_VERSION,
    classHeader,
    pageSize,
    parseOdoc,
    serialize,
    type DocStyle,
    type OdocDocument,
    type PageSettings,
  } from "./odoc";
  import PageSetupDialog from "./PageSetupDialog.svelte";
  import Ribbon, { type RibbonActions, type RibbonTab } from "./Ribbon.svelte";
  import { editorExtensions, fontById } from "./setup";
  import SpellPanel from "./SpellPanel.svelte";
  import { textStats } from "./stats";

  interface Props {
    /** The document to edit (the screen is created again for another one). */
    initial: OdocDocument;
    /** Its file, or null until the first save creates it. */
    initialPath: string | null;
    onclose: () => void;
  }

  let { initial, initialPath, onclose }: Props = $props();

  const uid = $props.id();
  const PX_PER_MM = 96 / 25.4;
  const start = untrack(() => structuredClone($state.snapshot(initial)));

  /** Everything but the text, which lives in the editor. */
  const meta = $state({
    id: start.id,
    title: start.title,
    created_at: start.created_at,
    page: start.page,
    style: start.style,
    header: start.header,
    footer: start.footer,
  });

  let path = $state(untrack(() => initialPath));
  let status = $state<SaveStatus | "new">(untrack(() => (initialPath ? "saved" : "new")));
  /** Text of the polite live region: «Guardado» after each save, the error if it fails. */
  let spoken = $state("");
  let editor = $state.raw<Editor | null>(null);
  let version = $state(0);
  let ribbonTab = $state<RibbonTab>("rb-inicio");
  let panel = $state<"none" | "find" | "replace" | "spell">("none");
  let panelKey = $state(0);
  let host: HTMLDivElement | undefined = $state();
  let headerInput: HTMLInputElement | undefined = $state();
  let footerInput: HTMLInputElement | undefined = $state();
  let bodyHeight = $state(0);
  /** The header or footer field used last, for «Nº de página» / «Total de páginas». */
  let lastMargin: "header" | "footer" = "footer";
  /** The text at the moment the screen closed, for the last save. */
  let frozen: OdocDocument["content"] | null = null;

  let imageOpen = $state(false);
  let imageMode = $state<"insert" | "alt">("insert");
  let imageAlt = $state("");
  let linkOpen = $state(false);
  let linkHref = $state("");
  let linkAskText = $state(false);
  let pageOpen = $state(false);
  let classOpen = $state(false);
  let backupsOpen = $state(false);

  function snapshot(): OdocDocument {
    return {
      format: ODOC_FORMAT,
      version: ODOC_VERSION,
      id: meta.id,
      title: meta.title.trim(),
      created_at: meta.created_at,
      updated_at: new Date().toISOString(),
      page: $state.snapshot(meta.page),
      style: $state.snapshot(meta.style),
      header: meta.header,
      footer: meta.footer,
      content: frozen ?? editor?.getJSON() ?? start.content,
    };
  }

  /** Writes the document; the first save creates its file in the output folder. */
  async function save(): Promise<void> {
    const content = serialize(snapshot());
    if (path === null) {
      path = (await createDoc(content)).path;
    } else {
      await saveDoc(path, content);
    }
    backupDoc(content).catch(() => {});
  }

  const autosave = createAutosave({
    save,
    onStatus(next) {
      status = next;
      if (next === "saved") spoken = es.editor.status.saved;
      else if (next === "error") spoken = es.editor.status.error;
      else if (next === "dirty") spoken = "";
    },
  });

  const touch = () => autosave.touch();

  function focusRibbon(): void {
    document.getElementById(`tab-${ribbonTab}`)?.focus();
  }

  function focusText(): void {
    editor?.commands.focus();
  }

  onMount(() => {
    if (!host) return;
    const ed = new Editor({
      element: host,
      extensions: editorExtensions({ onEscape: focusRibbon, spell: { check: spellCheck, delay: 700 } }),
      content: start.content,
      editorProps: {
        attributes: {
          role: "textbox",
          "aria-multiline": "true",
          "aria-label": es.editor.bodyLabel,
          "aria-describedby": `${uid}-hint`,
          lang: "es-ES",
          spellcheck: "false",
          class: "doc-text",
        },
      },
      // Read without tracking: panels run editor commands inside their effects.
      onTransaction: () => {
        version = untrack(() => version) + 1;
      },
      onUpdate: touch,
    });
    editor = ed;
    const resize =
      typeof ResizeObserver === "function"
        ? new ResizeObserver(() => (bodyHeight = host?.offsetHeight ?? 0))
        : null;
    resize?.observe(host);
    // The window is closing: save what is pending.
    const leave = () => void autosave.flush();
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      resize?.disconnect();
      frozen = ed.getJSON();
      void autosave.flush();
      ed.destroy();
    };
  });

  async function back(): Promise<void> {
    await autosave.flush();
    onclose();
  }

  function openPanel(which: "find" | "replace" | "spell"): void {
    panel = which;
    panelKey++;
  }

  function closePanel(): void {
    panel = "none";
    focusText();
  }

  function onKeydown(event: KeyboardEvent): void {
    const mod = (event.ctrlKey || event.metaKey) && !event.altKey;
    const key = event.key.toLowerCase();
    if (mod && key === "f") openPanel("find");
    else if (mod && key === "h") openPanel("replace");
    else if (mod && key === "s") void autosave.flush();
    else if (event.key === "F7") openPanel("spell");
    else return;
    event.preventDefault();
  }

  // ---- Ribbon actions ----

  async function exportWith(run: (doc: OdocDocument) => Promise<string | null>): Promise<void> {
    try {
      const out = await run(snapshot());
      if (out) announce(es.editor.exported.replace("{path}", out), "ok");
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  async function saveAs(): Promise<void> {
    try {
      await autosave.flush();
      const result = await saveDocAs(serialize(snapshot()));
      if (result) {
        path = result.path;
        announce(es.editor.exported.replace("{path}", result.path), "ok");
      }
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  function togglePageNumbers(): void {
    const footer = meta.footer.trim();
    if (/\{p[aá]ginas?\}/iu.test(footer)) {
      meta.footer = footer
        .replace(/\s*·?\s*p[aá]gina \{p[aá]gina\} de \{p[aá]ginas\}/iu, "")
        .replace(/\{p[aá]ginas?\}/giu, "")
        .trim();
    } else {
      meta.footer = footer ? `${footer} · ${CLASS_FOOTER}` : CLASS_FOOTER;
    }
    touch();
  }

  const actions: RibbonActions = {
    find: () => openPanel("find"),
    spelling: () => openPanel("spell"),
    image: () => {
      imageMode = "insert";
      imageOpen = true;
    },
    imageAlt: () => {
      imageMode = "alt";
      imageAlt = (editor?.getAttributes("image").alt as string | undefined) ?? "";
      imageOpen = true;
    },
    link: () => {
      if (!editor) return;
      linkHref = (editor.getAttributes("link").href as string | undefined) ?? "";
      linkAskText = editor.state.selection.empty && !editor.isActive("link");
      linkOpen = true;
    },
    orientation: (value) => {
      meta.page.orientation = value;
      touch();
    },
    margins: (preset) => {
      meta.page.margins = { ...MARGIN_PRESETS[preset] };
      touch();
    },
    pageSetup: () => (pageOpen = true),
    classFormat: () => (classOpen = true),
    header: () => headerInput?.focus(),
    footer: () => footerInput?.focus(),
    pageNumbers: togglePageNumbers,
    saveAs: () => void saveAs(),
    exportDocx: () => void exportWith(io.exportDocx),
    exportDotx: () => void exportWith(io.exportDotx),
    exportHtml: () => void exportWith(io.exportHtml),
    exportPdf: () => void exportWith(io.exportPdf),
    backups: () => (backupsOpen = true),
  };

  function insertImage(src: string, alt: string): void {
    editor?.chain().focus().setImage({ src, alt }).run();
  }

  function saveAlt(alt: string): void {
    editor?.chain().focus().updateAttributes("image", { alt }).run();
  }

  function insertLink(href: string, text: string): void {
    if (!editor) return;
    if (linkAskText) {
      editor
        .chain()
        .focus()
        .insertContent({ type: "text", text: text || href, marks: [{ type: "link", attrs: { href } }] })
        .run();
    } else {
      editor.chain().focus().extendMarkRange("link").setLink({ href }).run();
    }
  }

  function applyPage(page: PageSettings, style: DocStyle): void {
    meta.page = page;
    meta.style = style;
    touch();
    announce(es.editor.pageSetup.applied, "ok");
  }

  function applyClass(input: ClassPaperInput): void {
    meta.style = { ...CLASS_STYLE };
    const header = classHeader(input.author, input.subject);
    if (header) meta.header = header;
    meta.footer = CLASS_FOOTER;
    touch();
    announce(es.editor.classDialog.applied, "ok");
  }

  /** Brings back an automatic copy; what is on screen is kept as a new copy first. */
  async function restore(content: string, when: string): Promise<boolean> {
    let doc: OdocDocument;
    try {
      doc = parseOdoc(content);
    } catch (e) {
      announce(errorMessage(e), "error");
      return false;
    }
    try {
      await backupDoc(serialize(snapshot()), true);
    } catch (e) {
      announce(`${es.editor.backups.keepFailed} ${errorMessage(e)}`, "error");
      return false;
    }
    meta.title = doc.title;
    meta.page = doc.page;
    meta.style = doc.style;
    meta.header = doc.header;
    meta.footer = doc.footer;
    editor?.commands.setContent(doc.content);
    touch();
    announce(es.editor.backups.restored.replace("{d}", when), "ok");
    return true;
  }

  /** Inserts a page-number field where the cursor is in the header or footer. */
  function insertField(field: string): void {
    const input = lastMargin === "header" ? headerInput : footerInput;
    if (!input) return;
    const value = meta[lastMargin];
    const at = input.selectionStart ?? value.length;
    const end = input.selectionEnd ?? at;
    meta[lastMargin] = (value.slice(0, at) + field + value.slice(end)).slice(0, 300);
    touch();
    input.focus();
    const caret = at + field.length;
    requestAnimationFrame(() => input.setSelectionRange(caret, caret));
  }

  // ---- Page view ----

  const size = $derived(pageSize(meta.page));
  const margins = $derived(meta.page.margins);
  /** Height of the text area of one page, in mm. */
  const bodyMm = $derived(Math.max(20, size.height - margins.top - margins.bottom));
  const pages = $derived(Math.max(1, Math.ceil((bodyHeight - 1) / (bodyMm * PX_PER_MM))));
  const breaks = $derived(Array.from({ length: pages - 1 }, (_, i) => i + 1));

  const stats = $derived.by(() => {
    void version;
    if (!editor) return { words: 0, characters: 0 };
    const doc = editor.state.doc;
    return textStats(doc.textBetween(0, doc.content.size, "\n", " "));
  });

  const statusText = $derived(es.editor.status[status]);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="screen" onkeydown={onKeydown}>
  <h2 class="sr-only">{meta.title || es.editor.untitled}</h2>
  <div class="topbar">
    <Button onclick={back}>
      <span aria-hidden="true">←</span>
      {es.editor.back}
    </Button>
    <label class="title">
      <span class="sr-only">{es.editor.docTitle}</span>
      <input
        type="text"
        bind:value={meta.title}
        oninput={touch}
        placeholder={es.editor.untitled}
        autocomplete="off"
        maxlength="200"
      />
    </label>
    <p class="save" data-status={status}>
      <span aria-hidden="true">{status === "saved" ? "✓" : status === "error" ? "⚠" : "…"}</span>
      {statusText}
    </p>
  </div>
  <p class="sr-only" role="status">{spoken}</p>

  {#if editor}
    <Ribbon
      {editor}
      {version}
      page={meta.page}
      style={meta.style}
      footer={meta.footer}
      bind:selected={ribbonTab}
      {actions}
    />
  {/if}

  {#if editor && panel !== "none"}
    {#key panelKey}
      {#if panel === "spell"}
        <SpellPanel {editor} {version} onclose={closePanel} />
      {:else}
        <FindBar {editor} {version} replaceFirst={panel === "replace"} onclose={closePanel} />
      {/if}
    {/key}
  {/if}

  <div class="desk">
    <div
      class="page"
      style:width="{size.width}mm"
      style:padding-left="{margins.left}mm"
      style:padding-right="{margins.right}mm"
      style:--doc-font={fontById(meta.style.font).stack}
      style:--doc-size="{meta.style.size_pt}pt"
      style:--doc-line={meta.style.line_height}
      style:--doc-align={meta.style.align}
    >
      <div class="margin top" style:min-height="{margins.top}mm">
        <label>
          <span class="sr-only">{es.editor.page.header}</span>
          <input
            bind:this={headerInput}
            bind:value={meta.header}
            oninput={touch}
            onfocus={() => (lastMargin = "header")}
            aria-describedby="{uid}-fields"
            placeholder={es.editor.page.headerPlaceholder}
            autocomplete="off"
            maxlength="300"
          />
        </label>
      </div>
      <div class="body" style:min-height="{bodyMm}mm">
        <div class="host" bind:this={host}></div>
        {#each breaks as n (n)}
          <div class="break" style:top="{n * bodyMm}mm" aria-hidden="true">
            <span>{es.editor.page.pageEnd.replace("{n}", String(n))}</span>
          </div>
        {/each}
      </div>
      <div class="margin bottom" style:min-height="{margins.bottom}mm">
        <label>
          <span class="sr-only">{es.editor.page.footer}</span>
          <input
            bind:this={footerInput}
            bind:value={meta.footer}
            oninput={touch}
            onfocus={() => (lastMargin = "footer")}
            placeholder={es.editor.page.footerPlaceholder}
            autocomplete="off"
            maxlength="300"
            aria-describedby="{uid}-fields"
          />
        </label>
        <div class="field-tools">
          <p id="{uid}-fields" class="fields">{es.editor.page.fieldsHint}</p>
          <button type="button" class="btn small" onclick={() => insertField(PAGE_FIELD)}>
            {es.editor.page.insertPage}
          </button>
          <button type="button" class="btn small" onclick={() => insertField(PAGES_FIELD)}>
            {es.editor.page.insertPages}
          </button>
        </div>
      </div>
    </div>
  </div>

  <div class="statusbar">
    <span>{es.editor.page.stats.replace("{w}", String(stats.words)).replace("{c}", String(stats.characters))}</span>
    <span>{es.editor.page.pages.replace("{n}", String(pages))}</span>
    <span id="{uid}-hint">{es.editor.escHint}</span>
    {#if path}<span class="path">{es.editor.savedIn.replace("{path}", path)}</span>{/if}
  </div>
</div>

<ImageDialog bind:open={imageOpen} mode={imageMode} alt={imageAlt} oninsert={insertImage} onsavealt={saveAlt} />
<LinkDialog bind:open={linkOpen} href={linkHref} askText={linkAskText} oninsert={insertLink} />
<PageSetupDialog bind:open={pageOpen} page={meta.page} style={meta.style} onapply={applyPage} />
<ClassPaperDialog bind:open={classOpen} mode="apply" title={meta.title} ondone={applyClass} />
<BackupsDialog bind:open={backupsOpen} docId={meta.id} onrestore={restore} />

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }
  .title {
    flex: 1 1 14rem;
  }
  .title input {
    width: 100%;
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-size: 1.25rem;
    font-weight: 700;
  }
  .save {
    margin: 0;
    font-weight: 600;
    min-width: 9rem;
  }
  .save[data-status="error"] {
    color: var(--danger);
  }
  .save[data-status="saved"] {
    color: var(--ok);
  }

  .desk {
    background: var(--surface-2);
    border-radius: var(--radius);
    padding: var(--space-4) var(--space-2);
    overflow-x: auto;
  }
  .page {
    box-sizing: border-box;
    max-width: 100%;
    margin: 0 auto;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--border);
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.15);
  }
  .margin {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .margin.top {
    justify-content: flex-end;
    padding-bottom: 3mm;
  }
  .margin.bottom {
    justify-content: flex-start;
    padding-top: 3mm;
  }
  .margin input {
    width: 100%;
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 1px dashed var(--border);
    border-radius: var(--radius);
    background: transparent;
    font-family: var(--doc-font);
    font-size: 0.875rem;
    color: var(--text);
  }
  .margin.top input {
    text-align: right;
  }
  .margin.bottom input {
    text-align: center;
  }
  .field-tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
  }
  .small {
    min-height: 2rem;
    min-width: 0;
    padding: var(--space-1) var(--space-2);
    font-size: 0.875rem;
  }
  .fields {
    flex-basis: 100%;
    margin: 0;
    font-size: 0.8125rem;
    color: var(--text-muted);
  }
  .body {
    position: relative;
  }
  .break {
    position: absolute;
    left: -2mm;
    right: -2mm;
    border-top: 2px dashed var(--border);
    pointer-events: none;
  }
  .break span {
    position: absolute;
    right: 0;
    top: 0;
    padding: 0 var(--space-1);
    background: var(--bg);
    color: var(--text-muted);
    font-size: 0.75rem;
  }

  .host :global(.doc-text) {
    min-height: inherit;
    font-family: var(--doc-font);
    font-size: var(--doc-size);
    line-height: var(--doc-line);
    text-align: var(--doc-align);
    overflow-wrap: break-word;
  }
  .host :global(.doc-text:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 2mm;
  }
  .host :global(.doc-text p) {
    margin: 0 0 0.5em;
  }
  .host :global(.doc-text :is(h1, h2, h3)) {
    font-weight: 700;
    line-height: 1.25;
    margin: 0.8em 0 0.4em;
    text-align: start;
  }
  .host :global(.doc-text h1) {
    font-size: 1.6em;
  }
  .host :global(.doc-text h2) {
    font-size: 1.3em;
  }
  .host :global(.doc-text h3) {
    font-size: 1.1em;
  }
  .host :global(.doc-text :is(ul, ol)) {
    padding-left: 1.5em;
    margin: 0 0 0.5em;
  }
  .host :global(.doc-text blockquote) {
    margin: 0 0 0.5em;
    padding-left: 1em;
    border-left: 3px solid var(--border);
  }
  .host :global(.doc-text pre) {
    font-family: "Courier New", "Liberation Mono", monospace;
    font-size: 0.9em;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 0.5em 0.75em;
    white-space: pre-wrap;
    text-align: start;
  }
  .host :global(.doc-text code) {
    font-family: "Courier New", "Liberation Mono", monospace;
  }
  .host :global(.doc-text a) {
    color: var(--primary-text);
    text-decoration: underline;
  }
  .host :global(.doc-text img) {
    max-width: 100%;
    height: auto;
  }
  .host :global(.doc-text table) {
    border-collapse: collapse;
    width: 100%;
    margin: 0 0 0.5em;
    table-layout: fixed;
  }
  .host :global(.doc-text :is(td, th)) {
    border: 1px solid var(--border);
    padding: 0.25em 0.5em;
    vertical-align: top;
    text-align: start;
  }
  .host :global(.doc-text th) {
    background: var(--surface);
    font-weight: 700;
  }
  .host :global(.doc-text :is(td, th) p) {
    margin: 0;
  }
  .host :global(.doc-text .selectedCell) {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .host :global(.ProseMirror-selectednode) {
    outline: 3px solid var(--focus);
  }
  .host :global(.doc-text p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder);
    float: left;
    height: 0;
    color: var(--text-muted);
    pointer-events: none;
  }
  /* Find: every match has a background; the current one also a thick outline. */
  .host :global(.find-match) {
    background: var(--surface-2);
    outline: 1px solid var(--border);
  }
  .host :global(.find-current) {
    outline: 3px solid var(--focus);
  }
  /* Spelling: a wavy underline (a shape, not only a colour). */
  .host :global(.spell-error) {
    text-decoration: underline wavy var(--danger);
    text-decoration-thickness: 1.5px;
    text-underline-offset: 0.2em;
  }
  .host :global(.spell-current) {
    outline: 2px solid var(--focus);
  }

  .statusbar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    font-size: 0.9375rem;
    color: var(--text-muted);
  }
  .path {
    overflow-wrap: anywhere;
  }

  /* Phone: the page fills the width with small margins; no page guides. */
  @media (max-width: 40rem) {
    .desk {
      padding: var(--space-2) 0;
    }
    .page {
      width: 100% !important;
      padding-inline: var(--space-3) !important;
    }
    .margin {
      min-height: 0 !important;
    }
    .break {
      display: none;
    }
  }
</style>
