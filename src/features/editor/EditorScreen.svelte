<!--
  Document editor (tasks 4.2–4.7, 4.11): title, ribbon, the page (A4 width,
  page-break guides, header and footer), find/replace and spelling panels,
  and a status bar with «Guardado» and the word count. Autosave runs 1.5 s
  after the last change; Esc inside the text goes back to the ribbon.
-->
<script lang="ts" module>
  /** Zoom of the page, in %; the last one chosen is kept while the app runs. */
  export const ZOOMS = [100, 125, 150, 175, 200] as const;
  let lastZoom: number | null = null;
</script>

<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Editor } from "@tiptap/core";
  import { onMount, tick, untrack } from "svelte";
  import { aiStatus, type AiTask } from "../../lib/api/ai";
  import { track } from "../../lib/api/client";
  import { ApiError, errorMessage, toApiError } from "../../lib/api/errors";
  import { backupDoc, createDoc, saveDoc, saveDocAs } from "../../lib/api/odoc";
  import { spellCheck } from "../../lib/api/spell";
  import { fileNameOf } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import { getTextSize } from "../../lib/ui/textSize.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import AiDialog from "./AiDialog.svelte";
  import { createAutosave, type SaveStatus } from "./autosave";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import BackupsDialog from "./BackupsDialog.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import ClassPaperDialog, { type ClassPaperInput } from "./ClassPaperDialog.svelte";
  import FindBar from "./FindBar.svelte";
  import ImageDialog from "./ImageDialog.svelte";
  import * as io from "./io";
  import LinkDialog from "./LinkDialog.svelte";
  import {
    CLASS_FOOTER,
    CLASS_STYLE,
    MARGIN_PRESETS,
    MAX_ODOC_BYTES,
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
  import { keepUnsaved, wasReopenedUnsaved } from "./unsaved";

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
  /** Reopened because its last changes could not be saved when the tab was left. */
  const reopenedUnsaved = wasReopenedUnsaved(start.id);
  /** Phones have no «Guardar como…»: they export to Word instead. */
  const phone = isPhone();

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
  let status = $state<SaveStatus | "new">(
    untrack(() => (reopenedUnsaved ? "dirty" : initialPath ? "saved" : "new")),
  );
  /**
   * Text of the polite live region: «Guardado» after the first save, Ctrl+S
   * and a save that works again after an error (not after every pause).
   */
  let spoken = $state("");
  /** Say «Guardado» after the next good save. */
  let sayNextSave = true;
  /** Why the last save failed, in words (shown with role="alert"); "" once a save works. */
  let saveError = $state("");
  /** «Volver a documentos» or closing the window found unsaved changes: ask what to do. */
  let leaveOpen = $state(false);
  /** What the user was doing when the dialog opened. */
  let leaveKind: "back" | "window" = "back";
  let leaveBusy = $state(false);
  /** Live region inside that dialog. */
  let leaveSaid = $state("");
  let editor = $state.raw<Editor | null>(null);
  let version = $state(0);
  let ribbonTab = $state<RibbonTab>("rb-inicio");
  let panel = $state<"none" | "find" | "replace" | "spell">("none");
  let panelKey = $state(0);
  let exporting = $state(false);
  /** The file exported last, with its «Abrir» and «Enviar» buttons. */
  let savedFile = $state("");
  let host: HTMLDivElement | undefined = $state();
  let headerInput: HTMLInputElement | undefined = $state();
  let footerInput: HTMLInputElement | undefined = $state();
  let bodyHeight = $state(0);
  /**
   * The text is sized in pt and the page in mm, so the app's text size does
   * not change them (WCAG 1.4.4): the zoom starts from it instead.
   */
  let zoom = $state(lastZoom ?? { normal: 100, grande: 125, "muy-grande": 150 }[getTextSize()]);
  /** The header or footer field used last, for «Nº de página» / «Total de páginas». */
  let lastMargin: "header" | "footer" = "footer";
  /** The text at the moment the screen closed, for the last save. */
  let frozen: OdocDocument["content"] | null = null;

  /** Host of the AI help when it is on (Ajustes), "" when off. */
  let aiHost = $state("");
  let aiOpen = $state(false);
  let aiTask = $state<AiTask>("correct");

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
    // The backend refuses it too, but only after the whole text has crossed over.
    if (content.length > MAX_ODOC_BYTES) throw new ApiError({ code: "odoc_too_big" });
    if (path === null) {
      path = (await createDoc(content)).path;
    } else {
      await saveDoc(path, content);
    }
    backupDoc(content).catch(() => {});
  }

  /** Sets the polite live region, so the same text is read again. */
  async function say(text: string): Promise<void> {
    spoken = "";
    await tick();
    spoken = text;
  }

  /** The reason in plain words, and whether trying again can help. */
  function failure(error: unknown): string {
    const message = errorMessage(error);
    return toApiError(error).code === "odoc_too_big" ? message : `${message} ${es.editor.status.retryHint}`;
  }

  const autosave = createAutosave({
    save,
    onStatus(next, error) {
      status = next;
      if (next === "saved") {
        if (sayNextSave || saveError) void say(es.editor.status.saved);
        sayNextSave = false;
        saveError = "";
      } else if (next === "error") {
        saveError = failure(error);
      }
    },
  });

  const touch = () => autosave.touch();

  function focusRibbon(): void {
    document.getElementById(`tab-${ribbonTab}`)?.focus();
  }

  function focusText(): void {
    editor?.commands.focus();
  }

  /** Room the caret keeps from the edges of the window. */
  const clear = { right: 5, bottom: 40, left: 5 };
  /** How much of the window's top the ribbon covers once it stays there (0 on low screens). */
  function ribbonHeight(): number {
    const ribbon = document.querySelector<HTMLElement>(".ribbon");
    return ribbon && getComputedStyle(ribbon).position === "sticky" ? ribbon.offsetHeight : 0;
  }

  onMount(() => {
    aiStatus()
      .then((ai) => (aiHost = ai.enabled ? ai.host : ""))
      .catch(() => (aiHost = ""));
  });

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
        // The line being written stays clear of the ribbon, which stays at the top.
        scrollThreshold: { ...clear, get top() { return ribbonHeight() + 8; } },
        scrollMargin: { ...clear, get top() { return ribbonHeight() + 16; } },
      },
      // Read without tracking: panels run editor commands inside their effects.
      onTransaction: () => {
        version = untrack(() => version) + 1;
      },
      onUpdate: touch,
    });
    editor = ed;
    if (reopenedUnsaved) {
      autosave.touch();
      announce(es.editor.reopened.replace("{t}", start.title || es.editor.untitled));
    }
    const resize =
      typeof ResizeObserver === "function"
        ? new ResizeObserver(() => (bodyHeight = host?.offsetHeight ?? 0))
        : null;
    resize?.observe(host);
    // The page is going away or out of sight (Android: the app goes to the
    // background, where it may be closed without warning): save now.
    const leave = () => void autosave.flush();
    const hidden = () => {
      if (document.visibilityState === "hidden") void autosave.flush();
    };
    window.addEventListener("pagehide", leave);
    document.addEventListener("visibilitychange", hidden);
    let stopWatching: (() => void) | undefined;
    let gone = false;
    void watchWindowClose().then((stop) => {
      if (gone) stop?.();
      else stopWatching = stop;
    });
    return () => {
      gone = true;
      stopWatching?.();
      window.removeEventListener("pagehide", leave);
      document.removeEventListener("visibilitychange", hidden);
      resize?.disconnect();
      frozen = ed.getJSON();
      // Locking waits for this (see lockApp), so the copy is written first.
      track(closeOut());
      ed.destroy();
    };
  });

  /**
   * The screen closes without asking (another tab, the app locks): last save.
   * If it fails, the text is kept in memory to reopen it, and as a copy.
   */
  async function closeOut(): Promise<void> {
    if (await autosave.flush()) return;
    const doc = snapshot();
    keepUnsaved({ kind: "doc", doc, path });
    await backupDoc(serialize(doc), true).catch(() => {});
  }

  /**
   * Desktop: closing the window first finishes the last save (an IPC call
   * started on `pagehide` may never finish), and asks if it fails.
   */
  async function watchWindowClose(): Promise<(() => void) | undefined> {
    if (!isTauri() || phone) return undefined;
    try {
      return await getCurrentWindow().onCloseRequested(async (event) => {
        if (await autosave.flush()) return; // the window closes
        event.preventDefault();
        askLeave("window");
      });
    } catch {
      return undefined; // no window API here: `pagehide` is all there is
    }
  }

  function askLeave(kind: "back" | "window"): void {
    leaveKind = kind;
    leaveSaid = "";
    leaveOpen = true;
  }

  async function back(): Promise<void> {
    if (await autosave.flush()) onclose();
    else askLeave("back");
  }

  /** Ctrl+S or «Volver a intentar»: writes now and says «Guardado». */
  async function saveNow(): Promise<boolean> {
    sayNextSave = true;
    autosave.touch();
    return autosave.flush();
  }

  /** The changes are safe (or the user gave them up): leave the screen or close the window. */
  function leaveNow(): void {
    leaveOpen = false;
    if (leaveKind === "back") {
      onclose();
      return;
    }
    getCurrentWindow()
      .destroy()
      .catch(() => {});
  }

  async function leaveAfter(work: () => Promise<boolean>): Promise<void> {
    leaveBusy = true;
    try {
      if (await work()) leaveNow();
    } finally {
      leaveBusy = false;
    }
  }

  function leaveRetry(): void {
    void leaveAfter(async () => {
      if (await saveNow()) return true;
      // The page behind the dialog is inert: say it inside the dialog.
      leaveSaid = "";
      await tick();
      leaveSaid = `${es.editor.leave.failedAgain} ${saveError}`;
      return false;
    });
  }

  function leaveKeepCopy(): void {
    void leaveAfter(async () => {
      if (!phone) return saveAs();
      // The .odoc file still lacks the changes, but they are in the Word file.
      const exported = await exportWith(io.exportDocx);
      if (exported) autosave.discard();
      return exported;
    });
  }

  function leaveWithoutSaving(): void {
    autosave.discard();
    leaveNow();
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
    else if (mod && key === "s") void saveNow();
    else if (event.key === "F7") openPanel("spell");
    else return;
    event.preventDefault();
  }

  // ---- Ribbon actions ----

  /** True once the file is written (false if cancelled or failed). */
  async function exportWith(run: (doc: OdocDocument) => Promise<string | null>): Promise<boolean> {
    exporting = true;
    try {
      const out = await run(snapshot());
      if (out) {
        savedFile = out;
        announce(es.editor.exported.replace("{path}", phone ? fileNameOf(out) : out), "ok");
      }
      return out !== null;
    } catch (e) {
      announce(errorMessage(e), "error");
      return false;
    } finally {
      exporting = false;
    }
  }

  /** True once the document is in its new file (false if cancelled or failed). */
  async function saveAs(): Promise<boolean> {
    try {
      await autosave.flush();
      // The copy is another document: its own id, so its automatic copies are its own.
      const copy = { ...snapshot(), id: crypto.randomUUID() };
      const result = await saveDocAs(serialize(copy));
      if (!result) return false;
      meta.id = copy.id;
      path = result.path;
      announce(es.editor.exported.replace("{path}", result.path), "ok");
      // A save that failed before is now written to the new file.
      await autosave.flush();
      return true;
    } catch (e) {
      announce(errorMessage(e), "error");
      return false;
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
    ai: (task) => {
      aiTask = task;
      aiOpen = true;
    },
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
    <Button icon="back" onclick={back}>{es.editor.back}</Button>
    <label class="title">
      <span class="field-label">{es.editor.docTitle}</span>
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
      <Icon name={status === "saved" ? "ok" : status === "error" ? "warn" : "edit"} />
      {statusText}
    </p>
    {#if status === "error"}
      <Button onclick={() => void saveNow()}>{es.editor.status.retry}</Button>
    {/if}
  </div>
  <p class="sr-only" role="status">{spoken}</p>
  <!-- Always in the page, so the reason is read out as soon as it appears. -->
  <div class="save-error" role="alert">
    {#if status === "error" && saveError}<p>{saveError}</p>{/if}
  </div>

  {#if editor}
    <Ribbon
      {editor}
      {version}
      page={meta.page}
      style={meta.style}
      footer={meta.footer}
      bind:selected={ribbonTab}
      {actions}
      {phone}
      {exporting}
      ai={aiHost !== ""}
    />
  {/if}

  {#if savedFile}
    <SavedFile
      path={savedFile}
      folder={false}
      {phone}
      onclose={() => {
        savedFile = "";
        editor?.commands.focus();
      }}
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
      style:zoom={zoom / 100}
      style:width="{size.width}mm"
      style:padding-left="{margins.left}mm"
      style:padding-right="{margins.right}mm"
      style:--doc-font={fontById(meta.style.font).stack}
      style:--doc-size="{meta.style.size_pt}pt"
      style:--doc-line={meta.style.line_height}
      style:--doc-align={meta.style.align}
    >
      <div class="margin top" style:min-height="{margins.top}mm">
        <label class="field">
          <span class="field-label">{es.editor.page.header}</span>
          <input
            bind:this={headerInput}
            bind:value={meta.header}
            oninput={touch}
            onfocus={() => (lastMargin = "header")}
            aria-describedby="{uid}-fields"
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
        <label class="field">
          <span class="field-label">{es.editor.page.footer}</span>
          <input
            bind:this={footerInput}
            bind:value={meta.footer}
            oninput={touch}
            onfocus={() => (lastMargin = "footer")}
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
    <label class="zoom">
      <span>{es.editor.page.zoom}</span>
      <select
        value={zoom}
        onchange={(e) => (zoom = lastZoom = Number((e.currentTarget as HTMLSelectElement).value))}
      >
        {#each ZOOMS as z (z)}
          <option value={z}>{`${z}\u00a0%`}</option>
        {/each}
      </select>
    </label>
    <span id="{uid}-hint">{es.editor.escHint}</span>
    {#if path}<span class="path">{es.editor.savedIn.replace("{path}", path)}</span>{/if}
  </div>
</div>

<ImageDialog bind:open={imageOpen} mode={imageMode} alt={imageAlt} oninsert={insertImage} onsavealt={saveAlt} />
<LinkDialog bind:open={linkOpen} href={linkHref} askText={linkAskText} oninsert={insertLink} />
<PageSetupDialog bind:open={pageOpen} page={meta.page} style={meta.style} onapply={applyPage} />
<ClassPaperDialog bind:open={classOpen} mode="apply" title={meta.title} ondone={applyClass} />
<BackupsDialog bind:open={backupsOpen} docId={meta.id} onrestore={restore} />
{#if editor}<AiDialog bind:open={aiOpen} {editor} task={aiTask} host={aiHost} />{/if}
<Dialog
  bind:open={leaveOpen}
  role="alertdialog"
  title={es.editor.leave.title}
  describedby="{uid}-leave"
  closeLabel={es.editor.leave.stay}
>
  <div id="{uid}-leave">
    <p>{es.editor.leave.intro}</p>
    {#if saveError}<p>{saveError}</p>{/if}
  </div>
  <p class="sr-only" role="status">{leaveSaid}</p>
  {#snippet actions()}
    <Button variant="primary" busy={leaveBusy} onclick={leaveRetry}>{es.editor.status.retry}</Button>
    <Button busy={leaveBusy} onclick={leaveKeepCopy}>{phone ? es.editor.leave.exportDocx : es.editor.leave.saveAs}</Button>
    <Button variant="danger" busy={leaveBusy} onclick={leaveWithoutSaving}>{es.editor.leave.discard}</Button>
  {/snippet}
</Dialog>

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
  /* Small visible names: the fields have no placeholder-only labels (REVIEW-phase4 L10). */
  .title,
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
  }
  .field-label {
    font-size: 0.8125rem;
    font-weight: 600;
    color: var(--text-muted);
  }
  .title input {
    width: 100%;
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-size: 1.25rem;
    font-weight: 700;
  }
  .save {
    display: flex;
    align-items: center;
    gap: 0.375rem;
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
  .save-error p {
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }

  .desk {
    background: var(--surface-2);
    border-radius: var(--radius-sheet);
    padding: var(--space-4) var(--space-2);
    overflow-x: auto;
  }
  .page {
    box-sizing: border-box;
    max-width: 100%;
    margin: 0 auto;
    background: var(--bg);
    color: var(--text);
    border-radius: 0.25rem;
    box-shadow: var(--shadow);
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
  .zoom {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }
  .zoom select {
    min-height: 2rem;
    padding: 0 var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text);
    font-size: 1rem;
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
