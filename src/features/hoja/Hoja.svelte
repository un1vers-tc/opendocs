<script lang="ts">
  /**
   * Simple spreadsheet. Accessible grid (ARIA grid pattern with one tab stop):
   * arrows, Tab/Shift+Tab, Enter/F2 to edit, Esc to cancel, a labelled formula
   * bar, and a live region that announces the selected cell.
   */
  import { onDestroy, onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { openSheet, saveSheet } from "../../lib/api/hoja";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { cellName, columnName } from "./address";
  import { createEngine, type SheetEngine } from "./engine";
  import { errorExplanation } from "./explain";
  import { FORMAT_IDS, formatNumber, type FormatId } from "./format";
  import {
    COLS,
    ROWS,
    SheetFileError,
    key,
    parseSheet,
    serializeSheet,
    type SheetData,
  } from "./sheetFile";

  const t = es.hoja;
  const uid = $props.id();
  const PAGE = 10;

  type Mode = "nav" | "cell" | "bar";
  interface View {
    text: string;
    align: "left" | "right" | "center";
    error: { code: string; type: string } | null;
  }

  let engine: SheetEngine | null = $state.raw(null);
  let loadFailed = $state(false);
  let destroyed = false;

  // What the user typed and the formats; plain maps plus a counter that tells the view to refresh.
  let raw = new Map<string, string>();
  let formats = new Map<string, FormatId>();
  let rev = $state(0);

  let row = $state(0);
  let col = $state(0);
  let mode = $state<Mode>("nav");
  let draft = $state("");
  let live = $state("");
  let dirty = $state(false);
  let fileName = $state<string | null>(null);
  let pending = $state<"new" | "open" | null>(null);
  let problem = $state("");
  let gridEl: HTMLTableElement | undefined = $state();

  const activeName = $derived(cellName(row, col));
  const activeRaw = $derived.by(() => {
    void rev;
    return raw.get(key(row, col)) ?? "";
  });
  const activeFormat = $derived.by((): FormatId => {
    void rev;
    return formats.get(key(row, col)) ?? "auto";
  });
  const activeView = $derived(engine ? view(row, col) : null);
  const barValue = $derived(mode === "nav" ? activeRaw : draft);

  function view(r: number, c: number): View {
    void rev;
    const result = engine!.get(r, c);
    const format = formats.get(key(r, c)) ?? "auto";
    switch (result.kind) {
      case "number":
        return {
          text: formatNumber(result.value, format === "auto" ? result.hint : format),
          align: "right",
          error: null,
        };
      case "text":
        return { text: result.value, align: "left", error: null };
      case "boolean":
        return { text: result.value ? "VERDADERO" : "FALSO", align: "center", error: null };
      case "error":
        return { text: result.code, align: "center", error: { code: result.code, type: result.type } };
      default:
        return { text: "", align: "left", error: null };
    }
  }

  const errorText = (error: { code: string; type: string }): string =>
    t.errorLine.replace("{code}", error.code).replace("{explanation}", errorExplanation(error.type));

  /* ---- loading ---- */

  async function load(data: SheetData): Promise<void> {
    const previous = engine;
    raw = new Map(data.cells);
    formats = new Map(data.formats);
    const next = await createEngine(ROWS, COLS, raw, key);
    if (destroyed) {
      next.destroy();
      return;
    }
    engine = next;
    previous?.destroy();
    row = 0;
    col = 0;
    mode = "nav";
    dirty = false;
    rev++;
  }

  onMount(() => {
    load({ cells: new Map(), formats: new Map() }).catch(() => (loadFailed = true));
  });
  onDestroy(() => {
    destroyed = true;
    engine?.destroy();
  });

  /* ---- announcing ---- */

  function describeCell(r: number, c: number): string {
    const v = view(r, c);
    const content = raw.get(key(r, c)) ?? "";
    const parts = [v.text || t.announceEmpty];
    if (content.startsWith("=")) parts.push(t.announceFormula.replace("{formula}", content));
    if (v.error) parts.push(errorExplanation(v.error.type));
    return t.announceCell.replace("{cell}", cellName(r, c)).replace("{value}", parts.join(", "));
  }

  const announceActive = () => (live = describeCell(row, col));

  /* ---- editing ---- */

  function setRaw(r: number, c: number, value: string): void {
    const k = key(r, c);
    const next = value.trim() === "" ? "" : value;
    if ((raw.get(k) ?? "") === next) return;
    if (next === "") raw.delete(k);
    else raw.set(k, next);
    engine!.set(r, c, next);
    dirty = true;
    rev++;
  }

  async function focusCell(): Promise<void> {
    await tick();
    gridEl?.querySelector<HTMLElement>(`[data-r="${row}"][data-c="${col}"]`)?.focus();
  }

  function select(r: number, c: number): void {
    row = Math.min(Math.max(r, 0), ROWS - 1);
    col = Math.min(Math.max(c, 0), COLS - 1);
    announceActive();
  }

  function startEdit(initial?: string): void {
    draft = initial ?? activeRaw;
    mode = "cell";
    live = t.announceEdit.replace("{cell}", activeName);
  }

  function commit(): void {
    if (mode === "nav") return;
    const was = mode;
    mode = "nav";
    setRaw(row, col, draft);
    draft = "";
    live = t.announceSaved.replace("{cell}", activeName);
    if (was === "bar") void focusCell();
  }

  function cancel(): void {
    mode = "nav";
    draft = "";
    live = t.announceCancel.replace("{cell}", activeName);
    void focusCell();
  }

  function commitAndMove(dr: number, dc: number): void {
    commit();
    select(row + dr, col + dc);
    void focusCell();
  }

  function onCellInputKey(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      commitAndMove(event.shiftKey ? -1 : 1, 0);
    } else if (event.key === "Tab") {
      event.preventDefault();
      commitAndMove(0, event.shiftKey ? -1 : 1);
    } else if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    }
  }

  function onBarKey(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      commit();
      void focusCell();
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (mode === "nav") void focusCell();
      else cancel();
    }
  }

  function onBarInput(event: Event & { currentTarget: HTMLInputElement }): void {
    if (mode === "nav") mode = "bar";
    draft = event.currentTarget.value;
  }

  function atEditBlur(): void {
    // Leaving the box with the mouse or Tab keeps what was typed.
    if (mode !== "nav") commit();
  }

  /* ---- keyboard in the grid ---- */

  function onGridKeydown(event: KeyboardEvent): void {
    if (mode !== "nav") return;
    if (event.altKey || event.metaKey) return;
    const ctrl = event.ctrlKey;
    let handled = true;
    switch (event.key) {
      case "ArrowUp":
        select(row - 1, col);
        break;
      case "ArrowDown":
        select(row + 1, col);
        break;
      case "ArrowLeft":
        select(row, col - 1);
        break;
      case "ArrowRight":
        select(row, col + 1);
        break;
      case "Home":
        select(ctrl ? 0 : row, 0);
        break;
      case "End":
        select(ctrl ? ROWS - 1 : row, COLS - 1);
        break;
      case "PageUp":
        select(row - PAGE, col);
        break;
      case "PageDown":
        select(row + PAGE, col);
        break;
      case "Tab": {
        const forward = !event.shiftKey;
        // At the very first or last cell Tab leaves the grid (no keyboard trap).
        if (forward && row === ROWS - 1 && col === COLS - 1) return;
        if (!forward && row === 0 && col === 0) return;
        if (forward) select(col === COLS - 1 ? row + 1 : row, col === COLS - 1 ? 0 : col + 1);
        else select(col === 0 ? row - 1 : row, col === 0 ? COLS - 1 : col - 1);
        break;
      }
      case "Enter":
      case "F2":
        startEdit();
        break;
      case "Delete":
      case "Backspace":
        setRaw(row, col, "");
        announceActive();
        break;
      default:
        if (!ctrl && event.key.length === 1) startEdit(event.key);
        else handled = false;
    }
    if (handled) {
      event.preventDefault();
      if (mode === "nav") void focusCell();
    }
  }

  function onGridFocusIn(event: FocusEvent): void {
    // Announce when the focus comes into the grid from outside.
    if (!(event.relatedTarget instanceof Node) || !gridEl?.contains(event.relatedTarget)) {
      if (mode === "nav") announceActive();
    }
  }

  function atStart(node: HTMLInputElement): void {
    node.focus();
    const end = node.value.length;
    node.setSelectionRange(end, end);
  }

  /* ---- formats ---- */

  function applyFormat(format: FormatId): void {
    const k = key(row, col);
    if (format === "auto") formats.delete(k);
    else formats.set(k, format);
    dirty = true;
    rev++;
    live = t.formatApplied.replace("{format}", t.formats[format]).replace("{cell}", activeName);
  }

  /* ---- files ---- */

  async function guarded<T>(action: () => Promise<T>): Promise<T | undefined> {
    problem = "";
    try {
      return await action();
    } catch (error) {
      problem = error instanceof SheetFileError
        ? error.problem === "too_new"
          ? t.fileTooNew
          : t.invalidFile
        : errorMessage(error);
      return undefined;
    }
  }

  const stem = (name: string) => name.replace(/\.ohoja$/i, "");

  async function save(): Promise<void> {
    const path = await guarded(() =>
      saveSheet(serializeSheet({ cells: raw, formats }), fileName ? stem(fileName) : t.defaultFileName),
    );
    if (!path) return;
    fileName = path.split(/[\\/]/).pop() ?? path;
    dirty = false;
    live = t.saved;
  }

  async function doOpen(): Promise<void> {
    pending = null;
    await guarded(async () => {
      const opened = await openSheet();
      if (!opened) return;
      await load(parseSheet(opened.content));
      fileName = opened.name;
      live = t.opened.replace("{name}", opened.name);
    });
  }

  async function doNew(): Promise<void> {
    pending = null;
    await guarded(async () => {
      await load({ cells: new Map(), formats: new Map() });
      fileName = null;
      live = t.newDone;
    });
  }

  function ask(action: "new" | "open"): void {
    if (dirty) pending = action;
    else void (action === "new" ? doNew() : doOpen());
  }
</script>

<section class="hoja" aria-labelledby="{uid}-title">
  <h3 id="{uid}-title">{t.title}{fileName ? ` · ${fileName}` : ""}</h3>
  <p class="muted">{t.help}</p>

  {#if loadFailed}
    <p role="alert" class="problem">{t.loadFailed}</p>
  {:else if !engine}
    <p role="status">{t.loading}</p>
  {:else}
    <div class="tools">
      <div class="group" role="group" aria-label={t.filesLabel}>
        <Button onclick={() => ask("new")}>{t.newSheet}</Button>
        <Button onclick={() => ask("open")}>{t.open}</Button>
        <Button variant="primary" onclick={save}>{t.save}</Button>
      </div>
      <div class="group" role="group" aria-label={t.formatsLabel}>
        {#each FORMAT_IDS as format (format)}
          <Button
            variant={activeFormat === format ? "primary" : "secondary"}
            aria-pressed={activeFormat === format}
            onclick={() => applyFormat(format)}
          >
            {t.formats[format]}
          </Button>
        {/each}
      </div>
    </div>

    {#if pending}
      <div class="notice" role="alert">
        <p>{t.unsaved}</p>
        <div class="group">
          <Button variant="danger" onclick={() => (pending === "new" ? doNew() : doOpen())}>
            {t.discard}
          </Button>
          <Button onclick={() => (pending = null)}>{t.keepEditing}</Button>
        </div>
      </div>
    {/if}
    {#if problem}<p role="alert" class="problem">⚠ {problem}</p>{/if}

    <div class="bar">
      <div class="name-box">
        <span class="bar-label">{t.cellName}</span>
        <strong>{activeName}</strong>
      </div>
      <div class="formula">
        <label class="bar-label" for="{uid}-formula">{t.formulaBar}</label>
        <input
          id="{uid}-formula"
          type="text"
          autocomplete="off"
          spellcheck="false"
          value={barValue}
          aria-describedby={activeView?.error ? `${uid}-problem` : undefined}
          oninput={onBarInput}
          onkeydown={onBarKey}
          onblur={atEditBlur}
        />
      </div>
    </div>
    {#if activeView?.error}
      <p class="problem" id="{uid}-problem">
        <strong>{t.problemTitle}.</strong>
        ⚠ {errorText(activeView.error)}
      </p>
    {/if}

    <div class="scroller">
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <table
        bind:this={gridEl}
        role="grid"
        aria-label={t.grid.replace("{rows}", String(ROWS)).replace("{cols}", String(COLS))}
        aria-rowcount={ROWS + 1}
        aria-colcount={COLS + 1}
        onkeydown={onGridKeydown}
        onfocusin={onGridFocusIn}
      >
        <thead>
          <tr>
            <th scope="col" class="corner"><span class="sr-only">{t.corner}</span></th>
            {#each { length: COLS } as _, c (c)}
              <th scope="col" class:active-head={c === col}>{columnName(c)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each { length: ROWS } as _, r (r)}
            <tr>
              <th scope="row" class:active-head={r === row}>{r + 1}</th>
              {#each { length: COLS } as _, c (c)}
                {@const active = r === row && c === col}
                {@const v = view(r, c)}
                <td
                  role="gridcell"
                  data-r={r}
                  data-c={c}
                  tabindex={active ? 0 : -1}
                  aria-selected={active}
                  class:active
                  class:is-error={v.error}
                  style:text-align={v.align}
                  onclick={() => select(r, c)}
                  ondblclick={() => {
                    select(r, c);
                    startEdit();
                  }}
                >
                  {#if active && mode === "cell"}
                    <input
                      class="cell-input"
                      type="text"
                      autocomplete="off"
                      spellcheck="false"
                      aria-label={t.editingCell.replace("{cell}", activeName)}
                      bind:value={draft}
                      onkeydown={onCellInputKey}
                      onblur={atEditBlur}
                      {@attach atStart}
                    />
                  {:else}
                    {v.text}
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    <p class="sr-only" role="status" aria-live="polite" aria-atomic="true">{live}</p>
  {/if}
</section>

<style>
  .hoja {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  h3 {
    margin: 0;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
  }

  .group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .notice,
  .problem {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--warn);
    border-radius: var(--radius);
    background: var(--surface);
  }

  .notice p {
    margin: 0 0 var(--space-2);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--space-2) var(--space-3);
  }

  .name-box {
    display: flex;
    flex-direction: column;
    min-width: 5rem;
  }

  .formula {
    display: flex;
    flex: 1 1 18rem;
    flex-direction: column;
  }

  .bar-label {
    font-size: 0.9rem;
    font-weight: 600;
  }

  .formula input {
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }

  .name-box strong {
    display: flex;
    align-items: center;
    min-height: var(--target);
  }

  .scroller {
    max-height: 60vh;
    overflow: auto;
    border: 2px solid var(--border);
    border-radius: var(--radius);
  }

  table {
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    height: 2.25rem;
    min-width: 6.5rem;
    max-width: 14rem;
    padding: 0 var(--space-2);
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    /* Keeps the focused cell out from under the sticky headers. */
    scroll-margin: 2.5rem 3.5rem;
  }

  th {
    position: sticky;
    z-index: 1;
    background: var(--surface-2);
    font-weight: 600;
    text-align: center;
  }

  thead th {
    top: 0;
  }

  tbody th {
    left: 0;
    min-width: 3rem;
  }

  .corner {
    left: 0;
    z-index: 2;
    min-width: 3rem;
  }

  /* The active row and column are marked by bold text, not only by colour. */
  .active-head {
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 800;
  }

  td.active {
    outline: 3px solid var(--focus);
    outline-offset: -3px;
    background: var(--surface);
  }

  td.is-error {
    font-weight: 700;
  }

  td.is-error::before {
    content: "⚠ ";
  }

  .cell-input {
    width: 100%;
    height: 100%;
    margin: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: transparent;
  }

  @media (prefers-reduced-motion: no-preference) {
    td {
      transition: background-color 0.1s;
    }
  }
</style>
