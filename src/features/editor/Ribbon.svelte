<!--
  Ribbon of the editor (task 4.3): a tab list (Inicio, Insertar, Diseño,
  Exportar) and, in each panel, one toolbar with a roving tabindex: Tab enters
  and leaves the toolbar, the arrows move inside it (WAI-ARIA toolbar).
  Formatting buttons give the focus back to the text; lists of choices keep it,
  so their options can be walked with the arrows.
-->
<script lang="ts" module>
  import type { AiTask } from "../../lib/api/ai";
  import type { MARGIN_PRESETS as PRESETS, Orientation } from "./odoc";

  export type MarginPreset = keyof typeof PRESETS;
  export type RibbonTab = "rb-inicio" | "rb-insertar" | "rb-diseno" | "rb-exportar";

  export interface RibbonActions {
    find(): void;
    spelling(): void;
    image(): void;
    imageAlt(): void;
    link(): void;
    orientation(value: Orientation): void;
    margins(preset: MarginPreset): void;
    pageSetup(): void;
    classFormat(): void;
    header(): void;
    footer(): void;
    pageNumbers(): void;
    saveAs(): void;
    exportDocx(): void;
    exportDotx(): void;
    exportHtml(): void;
    exportPdf(): void;
    backups(): void;
    /** «Corregir» / «Resumir» with the optional AI help. */
    ai(task: AiTask): void;
  }
</script>

<script lang="ts">
  import type { Editor } from "@tiptap/core";
  import { es } from "../../lib/i18n/es";
  import Tabs from "../../lib/ui/Tabs.svelte";
  import { LINE_SPACINGS } from "./layout";
  import { MARGIN_PRESETS, PAGE_FIELD, type DocStyle, type PageSettings } from "./odoc";
  import { roving } from "./roving";
  import { FONTS, FONT_SIZES_PT, fontOf } from "./setup";
  import ToolButton from "./ToolButton.svelte";

  interface Props {
    editor: Editor;
    /** Changes after every editor transaction, so the states below are read again. */
    version: number;
    page: PageSettings;
    style: DocStyle;
    footer: string;
    selected: RibbonTab;
    actions: RibbonActions;
    /** On a phone «Guardar como…» saves a copy in the documents folder. */
    phone?: boolean;
    /** One export at a time: the export buttons wait while one runs. */
    exporting?: boolean;
    /** The AI help is on (Ajustes): show «Corregir» and «Resumir». */
    ai?: boolean;
  }

  let { editor, version, page, style, footer, selected = $bindable(), actions, phone = false, exporting = false, ai = false }: Props = $props();

  const t = es.editor.tools;
  const k = es.editor.keys;

  const tabs: readonly { id: RibbonTab; label: string }[] = [
    { id: "rb-inicio", label: es.editor.tabs.inicio },
    { id: "rb-insertar", label: es.editor.tabs.insertar },
    { id: "rb-diseno", label: es.editor.tabs.diseno },
    { id: "rb-exportar", label: es.editor.tabs.exportar },
  ];

  /** Everything the buttons show, read again after each transaction. */
  const state = $derived.by(() => {
    void version;
    const text = editor.getAttributes("textStyle");
    const heading = editor.isActive("heading");
    const block = heading ? editor.getAttributes("heading") : editor.getAttributes("paragraph");
    const align = (block.textAlign as string | null) ?? style.align;
    return {
      canUndo: editor.can().undo(),
      canRedo: editor.can().redo(),
      font: text.fontFamily ? fontOf(text.fontFamily as string).id : "",
      size: typeof text.fontSize === "string" ? text.fontSize.replace(/pt$/, "") : "",
      bold: editor.isActive("bold"),
      italic: editor.isActive("italic"),
      underline: editor.isActive("underline"),
      strike: editor.isActive("strike"),
      block: heading ? `h${editor.getAttributes("heading").level as number}` : "p",
      align,
      lineHeight: (block.lineHeight as string | null) ?? "",
      bulletList: editor.isActive("bulletList"),
      orderedList: editor.isActive("orderedList"),
      table: editor.isActive("table"),
      image: editor.isActive("image"),
      link: editor.isActive("link"),
      codeBlock: editor.isActive("codeBlock"),
    };
  });

  const marginPreset = $derived(
    (Object.keys(MARGIN_PRESETS) as MarginPreset[]).find((key) => {
      const m = MARGIN_PRESETS[key];
      const p = page.margins;
      return m.top === p.top && m.right === p.right && m.bottom === p.bottom && m.left === p.left;
    }) ?? "custom",
  );

  const hasPageNumbers = $derived(footer.toLowerCase().includes("{p"));

  /** Runs a formatting command and gives the focus back to the text. */
  function run(command: (chain: ReturnType<Editor["chain"]>) => ReturnType<Editor["chain"]>): void {
    command(editor.chain().focus()).run();
  }

  /** Runs a command from a list of choices, keeping the focus on the list. */
  function apply(command: (chain: ReturnType<Editor["chain"]>) => ReturnType<Editor["chain"]>): void {
    command(editor.chain()).run();
  }

  function setFont(id: string): void {
    const font = FONTS.find((f) => f.id === id);
    apply((c) => (font ? c.setFontFamily(font.stack) : c.unsetFontFamily()));
  }

  function setSize(value: string): void {
    apply((c) => (value ? c.setFontSize(`${value}pt`) : c.unsetFontSize()));
  }

  function setBlock(value: string): void {
    const level = Number(value.slice(1));
    apply((c) =>
      value === "p" ? c.setParagraph() : c.setHeading({ level: level as 1 | 2 | 3 }),
    );
  }

  const value = (event: Event) => (event.currentTarget as HTMLSelectElement).value;
</script>

<div class="ribbon">
  <Tabs inline {tabs} bind:selected label={es.editor.ribbon} />

  <div role="tabpanel" id="panel-rb-inicio" aria-labelledby="tab-rb-inicio" hidden={selected !== "rb-inicio"}>
    <div class="toolbar" role="toolbar" aria-label={es.editor.tabs.inicio} use:roving>
      <div class="group">
        <ToolButton label={t.undo} title={k.undo} glyph="↶" disabled={!state.canUndo} onclick={() => run((c) => c.undo())} />
        <ToolButton label={t.redo} title={k.redo} glyph="↷" disabled={!state.canRedo} onclick={() => run((c) => c.redo())} />
      </div>
      <div class="group">
        <label class="pick">
          <span>{t.block}</span>
          <select data-roving value={state.block} onchange={(e) => setBlock(value(e))}>
            <option value="p">{t.paragraph}</option>
            {#each [1, 2, 3] as n (n)}
              <option value="h{n}">{t.heading.replace("{n}", String(n))}</option>
            {/each}
          </select>
        </label>
        <label class="pick">
          <span>{t.font}</span>
          <select data-roving value={state.font} onchange={(e) => setFont(value(e))}>
            <option value="">{t.sizeDefault}</option>
            {#each FONTS as font (font.id)}
              <option value={font.id}>{font.label}</option>
            {/each}
          </select>
        </label>
        <label class="pick">
          <span>{t.size}</span>
          <select data-roving value={state.size} onchange={(e) => setSize(value(e))}>
            <option value="">{t.sizeDefault}</option>
            {#each FONT_SIZES_PT as size (size)}
              <option value={String(size)}>{size}</option>
            {/each}
          </select>
        </label>
      </div>
      <div class="group">
        <ToolButton label={t.bold} title={k.bold} glyph="N" glyphClass="glyph-b" pressed={state.bold} onclick={() => run((c) => c.toggleBold())} />
        <ToolButton label={t.italic} title={k.italic} glyph="K" glyphClass="glyph-i" pressed={state.italic} onclick={() => run((c) => c.toggleItalic())} />
        <ToolButton label={t.underline} title={k.underline} glyph="S" glyphClass="glyph-u" pressed={state.underline} onclick={() => run((c) => c.toggleUnderline())} />
        <ToolButton label={t.strike} glyph="ab" glyphClass="glyph-s" pressed={state.strike} onclick={() => run((c) => c.toggleStrike())} />
      </div>
      <div class="group">
        <ToolButton label={t.alignLeft} glyph="⇤" pressed={state.align === "left"} onclick={() => run((c) => c.setTextAlign("left"))} />
        <ToolButton label={t.alignCenter} glyph="↔" pressed={state.align === "center"} onclick={() => run((c) => c.setTextAlign("center"))} />
        <ToolButton label={t.alignRight} glyph="⇥" pressed={state.align === "right"} onclick={() => run((c) => c.setTextAlign("right"))} />
        <ToolButton label={t.alignJustify} glyph="☰" pressed={state.align === "justify"} onclick={() => run((c) => c.setTextAlign("justify"))} />
        <label class="pick">
          <span>{t.lineSpacing}</span>
          <select data-roving value={state.lineHeight} onchange={(e) => apply((c) => c.setLineSpacing(value(e)))}>
            <option value="">{t.lineDefault} ({style.line_height.replace(".", ",")})</option>
            {#each LINE_SPACINGS as spacing (spacing)}
              <option value={spacing}>{spacing.replace(".", ",")}</option>
            {/each}
          </select>
        </label>
      </div>
      <div class="group">
        <ToolButton label={t.bulletList} glyph="•" pressed={state.bulletList} onclick={() => run((c) => c.toggleBulletList())} />
        <ToolButton label={t.orderedList} glyph="1." pressed={state.orderedList} onclick={() => run((c) => c.toggleOrderedList())} />
        <ToolButton label={t.outdent} glyph="⇠" onclick={() => run((c) => (state.bulletList || state.orderedList ? c.liftListItem("listItem") : c.outdent()))} />
        <ToolButton label={t.indent} glyph="⇢" onclick={() => run((c) => (state.bulletList || state.orderedList ? c.sinkListItem("listItem") : c.indent()))} />
      </div>
      <div class="group">
        <ToolButton label={t.find} title={k.find} glyph="⌕" onclick={actions.find} />
        <ToolButton label={t.spelling} title={k.spelling} glyph="✓" onclick={actions.spelling} />
      </div>
      {#if ai}
        <div class="group">
          <ToolButton label={es.editor.ai.correct} title={es.editor.ai.correctHint} glyph="✎" onclick={() => actions.ai("correct")} />
          <ToolButton label={es.editor.ai.summarize} title={es.editor.ai.summarizeHint} glyph="≡" onclick={() => actions.ai("summarize")} />
        </div>
      {/if}
    </div>
  </div>

  <div role="tabpanel" id="panel-rb-insertar" aria-labelledby="tab-rb-insertar" hidden={selected !== "rb-insertar"}>
    <div class="toolbar" role="toolbar" aria-label={es.editor.tabs.insertar} use:roving>
      <div class="group">
        <ToolButton label={t.image} glyph="▣" onclick={actions.image} />
        <ToolButton label={t.imageAlt} glyph="✎" disabled={!state.image} onclick={actions.imageAlt} />
      </div>
      <div class="group">
        <ToolButton label={t.table} glyph="▦" onclick={() => run((c) => c.insertTable({ rows: 3, cols: 3, withHeaderRow: true }))} />
        <ToolButton label={t.rowAfter} glyph="⊞" disabled={!state.table} onclick={() => run((c) => c.addRowAfter())} />
        <ToolButton label={t.colAfter} glyph="⊞" disabled={!state.table} onclick={() => run((c) => c.addColumnAfter())} />
        <ToolButton label={t.deleteRow} glyph="⊟" disabled={!state.table} onclick={() => run((c) => c.deleteRow())} />
        <ToolButton label={t.deleteCol} glyph="⊟" disabled={!state.table} onclick={() => run((c) => c.deleteColumn())} />
        <ToolButton label={t.deleteTable} glyph="✕" disabled={!state.table} onclick={() => run((c) => c.deleteTable())} />
      </div>
      <div class="group">
        <ToolButton label={t.link} glyph="↗" onclick={actions.link} />
        <ToolButton label={t.unlink} glyph="⊘" disabled={!state.link} onclick={() => run((c) => c.extendMarkRange("link").unsetLink())} />
        <ToolButton label={t.codeBlock} glyph={"{ }"} pressed={state.codeBlock} onclick={() => run((c) => c.toggleCodeBlock())} />
        <ToolButton label={t.rule} glyph="―" onclick={() => run((c) => c.setHorizontalRule())} />
      </div>
    </div>
  </div>

  <div role="tabpanel" id="panel-rb-diseno" aria-labelledby="tab-rb-diseno" hidden={selected !== "rb-diseno"}>
    <div class="toolbar" role="toolbar" aria-label={es.editor.tabs.diseno} use:roving>
      <div class="group">
        <label class="pick">
          <span>{t.orientation}</span>
          <select data-roving value={page.orientation} onchange={(e) => actions.orientation(value(e) as Orientation)}>
            <option value="portrait">{t.portrait}</option>
            <option value="landscape">{t.landscape}</option>
          </select>
        </label>
        <label class="pick">
          <span>{t.margins}</span>
          <!-- Choosing never opens a dialog (WCAG 3.2.2): the arrows change the value
               of a closed list. «Personalizados» is only shown; «Configurar
               página…» edits them. -->
          <select data-roving value={marginPreset} onchange={(e) => actions.margins(value(e) as MarginPreset)}>
            <option value="normal">{t.marginsNormal}</option>
            <option value="narrow">{t.marginsNarrow}</option>
            <option value="wide">{t.marginsWide}</option>
            {#if marginPreset === "custom"}
              <option value="custom" disabled>{t.marginsCustom}</option>
            {/if}
          </select>
        </label>
        <ToolButton label={t.pageSetup} glyph="⚙" onclick={actions.pageSetup} />
      </div>
      <div class="group">
        <ToolButton label={t.header} glyph="▔" onclick={actions.header} />
        <ToolButton label={t.footer} glyph="▁" onclick={actions.footer} />
        <ToolButton label={t.pageNumbers} title="{t.pageNumbers}: {PAGE_FIELD}" glyph="#" pressed={hasPageNumbers} onclick={actions.pageNumbers} />
      </div>
      <div class="group">
        <ToolButton label={t.classFormat} glyph="§" onclick={actions.classFormat} />
      </div>
    </div>
  </div>

  <div role="tabpanel" id="panel-rb-exportar" aria-labelledby="tab-rb-exportar" hidden={selected !== "rb-exportar"}>
    <div class="toolbar" role="toolbar" aria-label={es.editor.tabs.exportar} use:roving>
      <div class="group">
        <ToolButton label={phone ? t.saveCopy : t.saveAs} glyph="⤓" onclick={actions.saveAs} />
        <ToolButton label={t.backups} glyph="⟲" onclick={actions.backups} />
      </div>
      <div class="group">
        <ToolButton label={t.docx} glyph="W" disabled={exporting} onclick={actions.exportDocx} />
        <ToolButton label={t.dotx} glyph="W" disabled={exporting} onclick={actions.exportDotx} />
        <ToolButton label={t.pdf} glyph="P" disabled={exporting} onclick={actions.exportPdf} />
        <ToolButton label={t.html} glyph="◇" disabled={exporting} onclick={actions.exportHtml} />
      </div>
    </div>
  </div>
</div>

<style>
  .ribbon {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-1) var(--space-2) var(--space-2);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2) var(--space-3);
    padding-top: var(--space-2);
    border-top: 1px solid var(--border);
  }
  .group {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-1);
  }
  .group + .group {
    padding-inline-start: var(--space-3);
    border-inline-start: 1px solid var(--border);
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
    font-size: 0.8125rem;
  }
  .pick select {
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-size: 1rem;
    max-width: 12rem;
  }
  :global(.glyph-s) {
    text-decoration: line-through;
  }
  /* At hand while writing a long text. Not on low screens (a phone on its side
     with the keyboard up), where it would leave no room for the text. */
  @media (min-height: 36rem), (max-width: 40rem) and (min-height: 22rem) {
    .ribbon {
      position: sticky;
      top: 0;
      z-index: 5;
    }
    /* What gets the focus stays clear of it (WCAG 2.4.11). */
    :global(html:has(.ribbon)) {
      scroll-padding-top: 14rem;
    }
  }
  /* Phone: one row that slides sideways (the arrow keys and the finger move it),
     so the text is on the first screen. */
  @media (max-width: 40rem) {
    .ribbon {
      padding-inline: var(--space-1);
    }
    .toolbar {
      flex-wrap: nowrap;
      gap: var(--space-2);
      overflow-x: auto;
      overscroll-behavior-x: contain;
      scrollbar-width: thin;
      /* Room for the focus ring, which the scroller would cut. */
      padding: var(--space-2) 5px var(--space-1);
    }
    .group {
      flex: none;
      flex-wrap: nowrap;
    }
    .group + .group {
      padding-inline-start: var(--space-2);
    }
  }
</style>
