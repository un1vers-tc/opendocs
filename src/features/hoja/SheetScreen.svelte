<!--
  Spreadsheet (tasks 5.1–5.4, 5.7): title and «Guardado», number formats,
  export to .xlsx and .csv, what opening an .xlsx or .csv left out,
  the cell box and the formula bar, the grid (ARIA grid pattern, one tab
  stop), copy and paste, undo and redo (Ctrl+Z, Ctrl+Y and two buttons), the error of the active cell in plain words, and an empty state with
  an example. Autosave as in the editor: 1.5 s after the last change, into
  the output folder (the same file commands as `.odoc` documents).

  It opens in easy mode, for people who do not know Excel: no cell names or
  formulas on screen, plain words instead (easy.ts), ready-made lists and big
  buttons to add a line, take one out and add up (crates/core/src/sheet.rs).
  «Ver como Excel» shows the cell box and the formula bar.
-->
<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick, untrack } from "svelte";
  import { track } from "../../lib/api/client";
  import { ApiError, errorMessage, toApiError } from "../../lib/api/errors";
  import { backupDoc, createDoc, saveDoc, saveDocAs } from "../../lib/api/odoc";
  import { fileNameOf } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import {
    documentFromList,
    sheetAddLine,
    sheetAddUp,
    sheetRemoveLine,
    type ListCell,
    type SheetContent,
    type SheetEdit,
  } from "../../lib/api/tools";
  import type { DocKind } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { openInTab } from "../../lib/navigate.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { createAutosave, type SaveStatus } from "../editor/autosave";
  import BackupsDialog from "../editor/BackupsDialog.svelte";
  import { keepUnsaved, wasReopenedUnsaved } from "../editor/unsaved";
  import {
    cellName,
    columnName,
    parseCellName,
    parseRect,
    rectName,
    rectOf,
    rectSize,
    type Cell,
  } from "./address";
  import { isSameText, pasteOver, toTsv, type Clip } from "./clipboard";
  import {
    columnTitle,
    explainFormula,
    nextToFill,
    placeName,
    savedEasyMode,
    saveEasyMode,
    starters,
    type Starter,
  } from "./easy";
  import { createEngine, type SheetEngine } from "./engine";
  import { errorExplanation } from "./explain";
  import { FORMAT_IDS, type FormatId } from "./format";
  import { CSV_DEFAULTS, exportCsv, exportXlsx, type CsvSeparator, type SheetSource } from "./io";
  import { moveTo } from "./nav";
  import {
    MAX_CELL_CHARS,
    MAX_COLS,
    MAX_OHOJA_BYTES,
    MAX_ROWS,
    OHOJA_FORMAT,
    OHOJA_VERSION,
    parseSheet,
    serializeSheet,
    type OhojaSheet,
  } from "./ohoja";
  import { cellView, EMPTY_VIEW, type CellView } from "./view";

  interface Props {
    /** The sheet to edit (the screen is created again for another one). */
    initial: OhojaSheet;
    /** Its file, or null until the first save creates it. */
    initialPath: string | null;
    /** What opening an .xlsx or .csv left out, in plain words (io/index.ts). */
    notes?: string[];
    onclose: () => void;
  }

  let { initial, initialPath, notes = [], onclose }: Props = $props();

  const t = es.hoja;
  const uid = $props.id();
  const start = untrack(() => structuredClone($state.snapshot(initial)));
  /** Reopened because its last changes could not be saved when the tab was left. */
  const reopenedUnsaved = wasReopenedUnsaved(start.id);
  const phone = isPhone();
  /** Plain words and big buttons instead of cell names and formulas. */
  let easy = $state(savedEasyMode());

  // ---- The sheet ----

  let id = $state(start.id);
  let title = $state(start.title);
  let rows = $state(start.rows);
  let cols = $state(start.cols);
  /** What the user typed and the formats, by address; `views` is what the grid shows. */
  const cells = new Map(Object.entries(start.cells));
  const formats = new Map(Object.entries(start.formats));
  let filled = $state(cells.size);
  let views = $state<CellView[][]>([]);

  /**
   * What each row shows of the selection: the active column, the column being
   * edited, the selected columns and the active cell's name for screen
   * readers (-1 / "" when none). Only the rows that change are written, so
   * moving the selection updates two rows, not every cell (big sheets on a
   * phone stay quick).
   */
  interface RowMark {
    active: number;
    edit: number;
    from: number;
    to: number;
    label: string;
  }
  const NO_MARK: RowMark = { active: -1, edit: -1, from: -1, to: -1, label: "" };
  let marks = $state<RowMark[]>([]);
  /** Rows marked last time (plain: only the effect below reads it). */
  let markedRows: number[] = [];
  let engine = $state.raw<SheetEngine | null>(null);
  let loadFailed = $state(false);

  // ---- Selection and editing ----

  let active = $state<Cell>({ row: 0, col: 0 });
  /** The other corner of a block selected with Shift; null for one cell. */
  let anchor = $state<Cell | null>(null);
  const rect = $derived(rectOf(anchor ?? active, active));
  /** nav: moving around; cell: typing in the cell; bar: typing in the formula bar. */
  let mode = $state<"nav" | "cell" | "bar">("nav");
  let draft = $state("");
  /**
   * Writing started by typing a character: the arrows keep the text and move
   * on, as in other spreadsheets. After Enter, F2 or a double click they move
   * inside the text.
   */
  let typedEntry = false;
  /** The active cell had the focus when the pointer went down (a second tap edits it). */
  let tappedFocused = false;
  /** Text of the cell box while the user types in it (null: it shows the selection). */
  let boxText = $state<string | null>(null);
  let boxError = $state("");
  /** The screen's one polite live region (the grid and saving); the Toaster has the rest. */
  let live = $state("");
  let gridEl: HTMLTableElement | undefined = $state();

  // ---- Undo and redo ----

  interface CellChange {
    row: number;
    col: number;
    before: string;
    after: string;
  }
  interface FormatChange {
    row: number;
    col: number;
    before: FormatId;
    after: FormatId;
  }
  /** What one action changed (a typed cell, an erased block, a format): undone at once. */
  interface Step {
    cells: CellChange[];
    formats: FormatChange[];
  }
  /** Actions that can be undone; the oldest are forgotten first. */
  const MAX_STEPS = 100;
  const undoSteps: Step[] = [];
  const redoSteps: Step[] = [];
  let canUndo = $state(false);
  let canRedo = $state(false);

  // ---- Saving (as in the editor) ----

  let path = $state(untrack(() => initialPath));
  let status = $state<SaveStatus | "new">(
    untrack(() => (reopenedUnsaved ? "dirty" : initialPath ? "saved" : "new")),
  );
  let sayNextSave = true;
  let saveError = $state("");
  let leaveOpen = $state(false);
  let leaveKind: "back" | "window" = "back";
  let leaveBusy = $state(false);
  let leaveSaid = $state("");

  /** The file exported last, with its «Abrir» and «Enviar» buttons. */
  let savedFile = $state("");
  let backupsOpen = $state(false);

  // ---- Exporting and import notes ----

  let csvOpen = $state(false);
  let csvSeparator = $state<CsvSeparator>(CSV_DEFAULTS.separator);
  let csvBom = $state(CSV_DEFAULTS.bom);
  /** Shown after the screen is up, so the live region reads them. */
  let importNotes = $state<string[]>([]);

  const key = cellName;
  const rawAt = (row: number, col: number): string => cells.get(key(row, col)) ?? "";
  const formatAt = (row: number, col: number): FormatId => formats.get(key(row, col)) ?? "auto";
  const viewAt = (row: number, col: number): CellView =>
    engine ? cellView(engine.get(row, col), formatAt(row, col)) : EMPTY_VIEW;

  const activeName = $derived(cellName(active.row, active.col));
  const activeView = $derived(views[active.row]?.[active.col] ?? EMPTY_VIEW);
  /** Read in every derived that shows typed content or formats (the maps are not reactive). */
  let revision = $state(0);
  const activeRaw = $derived.by(() => {
    void revision;
    return rawAt(active.row, active.col);
  });
  const activeFormat = $derived.by(() => {
    void revision;
    return formatAt(active.row, active.col);
  });
  const barValue = $derived(mode === "nav" ? activeRaw : draft);
  const colNames = $derived(Array.from({ length: cols }, (_, c) => columnName(c)));

  /** «B6: 129,75 €, fórmula =SUMA(B2:B5)», and the error in words if there is one. */
  function describe(row: number, col: number, view: CellView, raw: string): string {
    if (easy) {
      const shown = view.error ? errorExplanation(view.error.type) : view.text || t.empty;
      const text = t.cellLabel.replace("{cell}", placeName(rawAt, { row, col })).replace("{value}", shown);
      return raw.startsWith("=") ? `${text}. ${explainFormula(raw, rawAt, { row, col })}` : text;
    }
    const parts = [view.error ? view.text : view.text || t.empty];
    if (raw.startsWith("=")) parts.push(t.formula.replace("{f}", raw));
    let text = t.cellLabel.replace("{cell}", cellName(row, col)).replace("{value}", parts.join(", "));
    if (view.error) text += `. ${errorExplanation(view.error.type)}`;
    return text;
  }

  const activeLabel = $derived(describe(active.row, active.col, activeView, activeRaw));
  /** Easy mode: how the active cell is called, and what its formula does. */
  const activePlace = $derived.by(() => {
    void revision;
    return placeName(rawAt, active);
  });
  const calculated = $derived(easy && activeRaw.startsWith("="));
  const activeFormula = $derived(calculated ? explainFormula(activeRaw, rawAt, active) : "");
  /** The first line is made only of titles: shown in bold in easy mode. */
  const hasTitles = $derived.by(() => {
    void revision;
    return Array.from({ length: cols }, (_, col) => col).some((col) => columnTitle(rawAt, { row: 1, col }) !== "");
  });

  $effect.pre(() => {
    const list = marks;
    const block = rect;
    const at = active;
    const editing = mode === "cell";
    const label = activeLabel;
    untrack(() => {
      const next = new Map<number, RowMark>();
      for (let r = block.top; r <= block.bottom && r < list.length; r++) {
        next.set(r, { ...NO_MARK, from: block.left, to: block.right });
      }
      if (at.row < list.length) {
        const row = next.get(at.row) ?? { ...NO_MARK };
        row.active = at.col;
        row.edit = editing ? at.col : -1;
        row.label = editing ? "" : label;
        next.set(at.row, row);
      }
      for (const r of new Set([...markedRows, ...next.keys()])) {
        const target = list[r];
        if (!target) continue;
        const want = next.get(r) ?? NO_MARK;
        // Only changed fields are written, so only their cells update.
        if (target.active !== want.active) target.active = want.active;
        if (target.edit !== want.edit) target.edit = want.edit;
        if (target.from !== want.from) target.from = want.from;
        if (target.to !== want.to) target.to = want.to;
        if (target.label !== want.label) target.label = want.label;
      }
      markedRows = [...next.keys()];
    });
  });

  function snapshot(): OhojaSheet {
    return {
      format: OHOJA_FORMAT,
      version: OHOJA_VERSION,
      id,
      title: title.trim(),
      created_at: start.created_at,
      updated_at: new Date().toISOString(),
      rows,
      cols,
      cells: Object.fromEntries(cells),
      formats: Object.fromEntries(formats),
    };
  }

  /** Writes the sheet; the first save creates its file in the output folder. */
  async function save(): Promise<void> {
    const content = serializeSheet(snapshot());
    if (content.length > MAX_OHOJA_BYTES) throw new ApiError({ code: "odoc_too_big" });
    if (path === null) {
      path = (await createDoc(content)).path;
    } else {
      await saveDoc(path, content);
    }
    backupDoc(content).catch(() => {});
  }

  /** Screen reader messages: the same text twice is read twice. */
  async function tell(text: string): Promise<void> {
    live = "";
    await tick();
    live = text;
  }

  function failure(error: unknown): string {
    const message = errorMessage(error);
    return toApiError(error).code === "odoc_too_big" ? message : `${message} ${es.editor.status.retryHint}`;
  }

  const autosave = createAutosave({
    save,
    onStatus(next, error) {
      status = next;
      if (next === "saved") {
        if (sayNextSave || saveError) void tell(es.editor.status.saved);
        sayNextSave = false;
        saveError = "";
      } else if (next === "error") {
        saveError = failure(error);
      }
    },
  });

  const touch = () => autosave.touch();

  // ---- Loading ----

  /** Builds every cell's view again (the sheet opened or grew). */
  function redraw(): void {
    views = allViews();
    marks = Array.from({ length: rows }, () => ({ ...NO_MARK }));
    markedRows = [];
  }

  function allViews(): CellView[][] {
    return Array.from({ length: rows }, (_, r) => Array.from({ length: cols }, (_, c) => viewAt(r, c)));
  }

  onMount(() => {
    let gone = false;
    createEngine(rows, cols, cells, key)
      .then((ready) => {
        if (gone) {
          ready.destroy();
          return;
        }
        engine = ready;
        redraw();
      })
      .catch(() => (loadFailed = true));
    const said = untrack(() => notes);
    if (said.length > 0) void tick().then(() => (importNotes = said));
    if (reopenedUnsaved) {
      autosave.touch();
      announce(es.editor.reopened.replace("{t}", start.title || t.untitled));
    }
    const leave = () => void autosave.flush();
    const hidden = () => {
      if (document.visibilityState === "hidden") void autosave.flush();
    };
    window.addEventListener("pagehide", leave);
    document.addEventListener("visibilitychange", hidden);
    let stopWatching: (() => void) | undefined;
    void watchWindowClose().then((stop) => {
      if (gone) stop?.();
      else stopWatching = stop;
    });
    return () => {
      gone = true;
      stopWatching?.();
      window.removeEventListener("pagehide", leave);
      document.removeEventListener("visibilitychange", hidden);
      if (mode !== "nav") commit();
      // Locking waits for this (see lockApp), so the copy is written first.
      track(closeOut());
      engine?.destroy();
    };
  });

  /** The screen closes without asking: last save, or keep the sheet in memory and as a copy. */
  async function closeOut(): Promise<void> {
    if (await autosave.flush()) return;
    const doc = snapshot();
    keepUnsaved({ kind: "sheet", doc, path });
    await backupDoc(serializeSheet(doc), true).catch(() => {});
  }

  async function watchWindowClose(): Promise<(() => void) | undefined> {
    if (!isTauri() || phone) return undefined;
    try {
      return await getCurrentWindow().onCloseRequested(async (event) => {
        if (await autosave.flush()) return;
        event.preventDefault();
        askLeave("window");
      });
    } catch {
      return undefined;
    }
  }

  // ---- Changing cells ----

  /** Sets typed content (one cell or many) and refreshes every result that changed. */
  function setCells(entries: { row: number; col: number; raw: string }[]): CellChange[] {
    if (!engine) return [];
    const real = entries
      .map((e) => ({ ...e, raw: e.raw.trim() === "" ? "" : e.raw.slice(0, MAX_CELL_CHARS) }))
      .filter((e) => rawAt(e.row, e.col) !== e.raw);
    if (real.length === 0) return [];
    const changes = real.map(({ row, col, raw }) => ({ row, col, before: rawAt(row, col), after: raw }));
    for (const { row, col, raw } of real) {
      if (raw === "") cells.delete(key(row, col));
      else cells.set(key(row, col), raw);
    }
    for (const { row, col } of engine.setMany(real)) {
      const line = views[row];
      if (line && col < line.length) line[col] = viewAt(row, col);
    }
    filled = cells.size;
    revision++;
    touch();
    return changes;
  }

  /** As `setCells`, and the change can be undone. */
  function write(entries: { row: number; col: number; raw: string }[]): CellChange[] {
    const changes = setCells(entries);
    remember({ cells: changes, formats: [] });
    return changes;
  }

  /** Sets the format of some cells and shows them again. */
  function setFormats(entries: { row: number; col: number; format: FormatId }[]): FormatChange[] {
    const changes: FormatChange[] = [];
    for (const { row, col, format } of entries) {
      const before = formatAt(row, col);
      if (before === format) continue;
      if (format === "auto") formats.delete(key(row, col));
      else formats.set(key(row, col), format);
      const line = views[row];
      if (line && col < line.length) line[col] = viewAt(row, col);
      changes.push({ row, col, before, after: format });
    }
    if (changes.length > 0) {
      revision++;
      touch();
    }
    return changes;
  }

  function remember(step: Step): void {
    if (step.cells.length === 0 && step.formats.length === 0) return;
    undoSteps.push(step);
    if (undoSteps.length > MAX_STEPS) undoSteps.shift();
    redoSteps.length = 0;
    canUndo = true;
    canRedo = false;
  }

  /** Undoes (`back`) or redoes the last action and selects the cells it changed. */
  function travel(back: boolean): void {
    if (mode !== "nav") commit();
    const step = (back ? undoSteps : redoSteps).pop();
    if (!step) {
      void tell(back ? t.nothingToUndo : t.nothingToRedo);
      return;
    }
    (back ? redoSteps : undoSteps).push(step);
    canUndo = undoSteps.length > 0;
    canRedo = redoSteps.length > 0;
    setCells(step.cells.map(({ row, col, before, after }) => ({ row, col, raw: back ? before : after })));
    setFormats(step.formats.map(({ row, col, before, after }) => ({ row, col, format: back ? before : after })));
    const changed = [...step.cells, ...step.formats];
    const rowsOf = changed.map((c) => c.row);
    const colsOf = changed.map((c) => c.col);
    const block = rectOf(
      { row: Math.min(...rowsOf), col: Math.min(...colsOf) },
      { row: Math.max(...rowsOf), col: Math.max(...colsOf) },
    );
    anchor = rectSize(block) > 1 ? { row: block.bottom, col: block.right } : null;
    active = { row: block.top, col: block.left };
    boxError = "";
    void tell((back ? t.undone : t.redone).replace("{range}", rectName(block)));
  }

  async function focusActive(): Promise<void> {
    await tick();
    gridEl?.querySelector<HTMLElement>(`[data-r="${active.row}"][data-c="${active.col}"]`)?.focus();
  }

  function select(to: Cell, extend: boolean): void {
    if (extend) anchor ??= { ...active };
    else anchor = null;
    active = to;
    boxError = "";
    if (extend) {
      const block = rectOf(anchor ?? to, to);
      void tell(t.announceSelected.replace("{range}", rectName(block)).replace("{n}", String(rectSize(block))));
    }
  }

  function startEdit(initialText?: string): void {
    if (calculated) {
      // Typing over a total by mistake would break the sums.
      void tell(`${activeFormula} ${t.easy.notByHand}`);
      announce(t.easy.notByHand);
      return;
    }
    anchor = null;
    typedEntry = initialText !== undefined;
    draft = initialText ?? activeRaw;
    mode = "cell";
  }

  /** Keeps what was typed in the cell or the bar. */
  function commit(): void {
    if (mode === "nav") return;
    mode = "nav";
    const at = { ...active };
    write([{ row: at.row, col: at.col, raw: draft }]);
    draft = "";
    const view = views[at.row]?.[at.col] ?? EMPTY_VIEW;
    void tell(describe(at.row, at.col, view, rawAt(at.row, at.col)));
  }

  function cancel(): void {
    mode = "nav";
    draft = "";
    void tell(t.announceCancel.replace("{cell}", activeName));
    void focusActive();
  }

  function commitAndMove(dr: number, dc: number): void {
    commit();
    select(
      {
        row: Math.min(Math.max(active.row + dr, 0), rows - 1),
        col: Math.min(Math.max(active.col + dc, 0), cols - 1),
      },
      false,
    );
    void focusActive();
  }

  function onCellInputKey(event: KeyboardEvent): void {
    if (event.key === "Enter" && easy && !event.shiftKey) {
      event.preventDefault();
      commit();
      void goOn(false);
    } else if (event.key === "Enter") {
      event.preventDefault();
      commitAndMove(event.shiftKey ? -1 : 1, 0);
    } else if (event.key === "Tab") {
      event.preventDefault();
      commitAndMove(0, event.shiftKey ? -1 : 1);
    } else if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (typedEntry && !event.shiftKey && !event.ctrlKey && !event.altKey) {
      const step = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[event.key];
      if (step) {
        event.preventDefault();
        commitAndMove(step[0]!, step[1]!);
      }
    }
  }

  function onBarInput(event: Event & { currentTarget: HTMLInputElement }): void {
    if (mode === "nav") {
      anchor = null;
      mode = "bar";
    }
    draft = event.currentTarget.value;
  }

  function onBarKey(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      commit();
      if (easy) void goOn(true);
      else void focusActive();
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (mode === "nav") void focusActive();
      else cancel();
    }
  }

  /** Leaving the cell or the bar with the mouse or Tab keeps what was typed. */
  function onEditBlur(): void {
    if (mode !== "nav") commit();
  }

  function clearSelection(): void {
    const block = rect;
    const entries: { row: number; col: number; raw: string }[] = [];
    for (let r = block.top; r <= block.bottom; r++) {
      for (let c = block.left; c <= block.right; c++) {
        // Easy mode: emptying a list leaves its sums; a sum goes when it is chosen alone.
        if (easy && rectSize(block) > 1 && rawAt(r, c).startsWith("=")) continue;
        entries.push({ row: r, col: c, raw: "" });
      }
    }
    const erased = write(entries).length;
    const said = erased === 0 ? t.announceAlreadyEmpty : erased === 1 ? t.announceCleared : t.announceClearedMany;
    void tell(said.replace("{range}", rectName(block)).replace("{n}", String(erased)));
  }

  // ---- Easy mode ----

  let barInput: HTMLInputElement | undefined = $state();
  let listOpen = $state(false);
  let working = false;

  function setMode(next: boolean): void {
    if (mode !== "nav") commit();
    easy = next;
    saveEasyMode(next);
    announce(next ? t.easy.on : t.easy.off, "ok");
    void focusActive();
  }

  async function focusBar(): Promise<void> {
    await tick();
    if (barInput) {
      barInput.focus();
      barInput.scrollIntoView?.({ block: "nearest" });
    } else {
      await focusActive();
    }
  }

  /** Runs an action of the core on the sheet; «Deshacer» takes it back at once. */
  async function act(action: (sheet: SheetContent) => Promise<SheetEdit>): Promise<SheetEdit | null> {
    if (mode !== "nav") commit();
    if (working) return null;
    working = true;
    const before = revision;
    try {
      const edit = await action({ cells: Object.fromEntries(cells), formats: Object.fromEntries(formats) });
      if (revision !== before) return null; // Something was typed meanwhile.
      const last = Math.max(edit.row, ...edit.changes.map((c) => c.row));
      const grows = last >= rows;
      if (grows) rows = last + 1;
      const typed = setCells(edit.changes);
      const kinds = edit.changes.map(({ row, col, format }) => ({ row, col, format: format as FormatId }));
      remember({ cells: typed, formats: setFormats(kinds) });
      if (grows) {
        redraw();
        touch();
      }
      select({ row: edit.row, col: edit.col }, false);
      return edit;
    } catch (error) {
      announce(errorMessage(error), "error");
      return null;
    } finally {
      working = false;
    }
  }

  async function addLine(): Promise<void> {
    const at = active.row;
    if (!(await act((sheet) => sheetAddLine(sheet, at)))) return;
    void tell(t.easy.lineReady.replace("{place}", placeName(rawAt, active)));
    await focusBar();
  }

  async function removeLine(): Promise<void> {
    const { row, col } = active;
    if (!(await act((sheet) => sheetRemoveLine(sheet, row, col)))) return;
    announce(t.easy.lineRemoved, "ok");
    await focusActive();
  }

  async function addUp(): Promise<void> {
    const block = { ...rect };
    const edit = await act((sheet) => sheetAddUp(sheet, block));
    if (!edit) return;
    const total = viewAt(active.row, active.col).text;
    announce((edit.changes.length > 0 ? t.easy.added : t.easy.alreadyAdded).replace("{v}", total), "ok");
    await focusActive();
  }

  /** After filling a cell: the next one of the list, or a new line at its end. */
  async function goOn(inBar: boolean): Promise<void> {
    const to = nextToFill(rawAt, active, cols);
    if (!to || to.row >= rows) {
      await addLine();
      return;
    }
    select(to, false);
    if (inBar) await focusBar();
    else await focusActive();
  }

  function fillStarter(starter: Starter): void {
    const at = (name: string) => parseCellName(name)!;
    // Only what the list needs: no sea of empty cells.
    rows = 12;
    cols = Object.keys(starter.cells).filter((name) => name.endsWith("1") && at(name).row === 0).length + 1;
    const typed = setCells(Object.entries(starter.cells).map(([name, raw]) => ({ ...at(name), raw })));
    const kinds = Object.entries(starter.formats).map(([name, format]) => ({ ...at(name), format: format as FormatId }));
    remember({ cells: typed, formats: setFormats(kinds) });
    if (!title.trim()) title = starter.title;
    redraw();
    select({ row: 1, col: 0 }, false);
    void tell(t.easy.starterDone);
    void focusBar();
  }

  /** What the list shows, for the core to make a document of it. */
  function shownList(): ListCell[][] {
    const last = Math.max(0, ...[...cells.keys()].map((name) => parseCellName(name)?.row ?? 0));
    return Array.from({ length: last + 1 }, (_, row) =>
      Array.from({ length: cols }, (_, col) => {
        const result = engine?.get(row, col);
        const view = viewAt(row, col);
        const isDate = result?.kind === "number" && (formatAt(row, col) === "date" || result.hint === "date");
        return {
          text: view.error ? "" : view.text.replace(/[\u00a0\u202f]/g, " "),
          number: result?.kind === "number" && !isDate ? result.value : null,
        };
      }),
    );
  }

  /** A draft with the lines of this list, opened in «Facturas y albaranes». */
  async function makeDocument(kind: DocKind): Promise<void> {
    if (mode !== "nav") commit();
    if (working) return;
    working = true;
    try {
      const made = await documentFromList(kind, shownList());
      listOpen = false;
      const missing = made.without_price;
      announce(
        missing === 0 ? t.toDocument.done : t.toDocument.doneMissing.replace("{n}", String(missing)),
        "ok",
      );
      openInTab(made.document.id);
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      working = false;
    }
  }

  // ---- Copy, cut and paste ----

  /** The block copied last here: keeps the formulas and formats the clipboard text loses. */
  let clip: Clip | null = null;

  /** Copies the selection (and empties it when cutting); returns the text for the clipboard. */
  function take(cut: boolean): string {
    const block = rect;
    const raw: string[][] = [];
    const kinds: FormatId[][] = [];
    const shown: string[][] = [];
    const entries: { row: number; col: number; raw: string }[] = [];
    for (let r = block.top; r <= block.bottom; r++) {
      const line: Cell[] = [];
      for (let c = block.left; c <= block.right; c++) line.push({ row: r, col: c });
      raw.push(line.map((at) => rawAt(at.row, at.col)));
      kinds.push(line.map((at) => formatAt(at.row, at.col)));
      // The spaces before «€» and «%» are no-break ones: other programs want plain ones.
      shown.push(line.map((at) => viewAt(at.row, at.col).text.replace(/[\u00a0\u202f]/g, " ")));
      entries.push(...line.map((at) => ({ ...at, raw: "" })));
    }
    clip = { text: toTsv(shown), from: { row: block.top, col: block.left }, raw, formats: kinds, cut };
    if (cut) write(entries);
    void tell((cut ? t.cutDone : t.copied).replace("{range}", rectName(block)));
    return clip.text;
  }

  function paste(text: string): void {
    if (text === "") {
      void tell(t.pasteNothing);
      return;
    }
    const done = pasteOver(rect, isSameText(clip, text) ? clip : text);
    const grows = done.rect.bottom >= rows || done.rect.right >= cols;
    rows = Math.max(rows, done.rect.bottom + 1);
    cols = Math.max(cols, done.rect.right + 1);
    // One action: «Deshacer» takes the content and the formats back at once.
    const typed = setCells(done.cells);
    const changed = done.cells.flatMap(({ row, col, format }) => (format ? [{ row, col, format }] : []));
    remember({ cells: typed, formats: setFormats(changed) });
    if (grows) redraw();
    active = { row: done.rect.top, col: done.rect.left };
    anchor = rectSize(done.rect) > 1 ? { row: done.rect.bottom, col: done.rect.right } : null;
    boxError = "";
    const said = (done.clipped ? t.pastedClipped : t.pasted)
      .replace("{range}", rectName(done.rect))
      .replace("{rows}", String(MAX_ROWS))
      .replace("{c}", columnName(MAX_COLS - 1));
    if (done.clipped) announce(said);
    else void tell(said);
    void focusActive();
  }

  /** Ctrl+C, Ctrl+X and Ctrl+V on the grid; while writing in a cell they act on its text. */
  function clipboardKeys(node: HTMLElement): () => void {
    // WebKit only sends these events without a text selection if the «before» ones are taken.
    const before = (event: Event) => {
      if (mode === "nav") event.preventDefault();
    };
    const copyOrCut = (event: ClipboardEvent) => {
      if (mode !== "nav") return;
      event.preventDefault();
      event.clipboardData?.setData("text/plain", take(event.type === "cut"));
    };
    const onPaste = (event: ClipboardEvent) => {
      if (mode !== "nav") return;
      event.preventDefault();
      paste(event.clipboardData?.getData("text/plain") ?? "");
    };
    const stop = new AbortController();
    const { signal } = stop;
    for (const name of ["beforecopy", "beforecut", "beforepaste"]) node.addEventListener(name, before, { signal });
    node.addEventListener("copy", copyOrCut, { signal });
    node.addEventListener("cut", copyOrCut, { signal });
    node.addEventListener("paste", onPaste, { signal });
    return () => stop.abort();
  }

  /** The buttons, for touch screens. */
  async function copyButton(cut: boolean): Promise<void> {
    if (mode !== "nav") commit();
    const text = take(cut);
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Not allowed here: it can still be pasted in this sheet.
    }
  }

  async function pasteButton(): Promise<void> {
    if (mode !== "nav") commit();
    let text: string | undefined;
    try {
      text = await navigator.clipboard.readText();
    } catch {
      text = clip?.text; // Many web views do not let a button read the clipboard.
    }
    if (text === undefined) announce(t.pasteBlocked);
    else paste(text);
  }

  // ---- Automatic copies ----

  /** Brings an automatic copy back; what is there now is kept as one more copy. */
  async function restore(content: string, when: string): Promise<boolean> {
    if (mode !== "nav") commit();
    let doc: OhojaSheet;
    let ready: SheetEngine;
    try {
      doc = parseSheet(content);
      ready = await createEngine(doc.rows, doc.cols, new Map(Object.entries(doc.cells)), key);
    } catch (e) {
      announce(errorMessage(e), "error");
      return false;
    }
    try {
      await backupDoc(serializeSheet(snapshot()), true);
    } catch (e) {
      ready.destroy();
      announce(`${es.editor.backups.keepFailed} ${errorMessage(e)}`, "error");
      return false;
    }
    engine?.destroy();
    engine = ready;
    title = doc.title;
    rows = doc.rows;
    cols = doc.cols;
    cells.clear();
    for (const [name, raw] of Object.entries(doc.cells)) cells.set(name, raw);
    formats.clear();
    for (const [name, format] of Object.entries(doc.formats)) formats.set(name, format);
    filled = cells.size;
    undoSteps.length = redoSteps.length = 0;
    canUndo = canRedo = false;
    active = { row: 0, col: 0 };
    anchor = null;
    revision++;
    redraw();
    touch();
    announce(es.editor.backups.restored.replace("{d}", when), "ok");
    return true;
  }

  // ---- Keyboard and pointer in the grid ----

  function onGridKeydown(event: KeyboardEvent): void {
    // Keys handled by the cell's text box (Enter, Esc…) arrive here too.
    if (mode !== "nav" || event.defaultPrevented || event.altKey || event.metaKey) return;
    const to = moveTo(event.key, event.ctrlKey, active, rows, cols);
    if (to) {
      select(to, event.shiftKey);
    } else if (event.key === "Enter" || event.key === "F2") {
      startEdit();
    } else if (event.key === "Delete" || event.key === "Backspace") {
      clearSelection();
    } else if (event.key === "Escape" && anchor) {
      anchor = null;
    } else if (!event.ctrlKey && event.key.length === 1) {
      // Typing replaces the content, as in other spreadsheets.
      startEdit(event.key);
    } else {
      return;
    }
    event.preventDefault();
    if (mode === "nav") void focusActive();
  }

  function cellOf(event: Event): Cell | null {
    const td = (event.target as HTMLElement).closest<HTMLElement>("td[data-r]");
    if (!td) return null;
    return { row: Number(td.dataset.r), col: Number(td.dataset.c) };
  }

  function onGridPointerdown(event: PointerEvent): void {
    const td = (event.target as HTMLElement).closest("td");
    tappedFocused = td !== null && td === document.activeElement;
  }

  function onGridClick(event: MouseEvent): void {
    const at = cellOf(event);
    if (!at || mode === "cell") return;
    const again =
      tappedFocused && !event.shiftKey && !anchor && at.row === active.row && at.col === active.col;
    tappedFocused = false;
    select(at, event.shiftKey);
    // A tap on the cell already chosen starts writing (phones have no F2).
    if (again) startEdit();
    else void focusActive();
  }

  function onGridDblclick(event: MouseEvent): void {
    const at = cellOf(event);
    if (!at || mode === "cell") return;
    select(at, false);
    startEdit();
  }

  function atEnd(node: HTMLInputElement): void {
    node.focus();
    node.setSelectionRange(node.value.length, node.value.length);
  }

  // ---- Cell box ----

  function onBoxKey(event: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (event.key === "Escape") {
      event.preventDefault();
      boxText = null;
      boxError = "";
      void focusActive();
      return;
    }
    if (event.key !== "Enter") return;
    event.preventDefault();
    const typed = event.currentTarget.value.trim();
    const block = parseRect(typed);
    if (!block || block.bottom >= rows || block.right >= cols) {
      boxError = t.cellBoxInvalid.replace("{v}", typed);
      return;
    }
    boxText = null;
    boxError = "";
    anchor = rectSize(block) > 1 ? { row: block.bottom, col: block.right } : null;
    active = { row: block.top, col: block.left };
    void focusActive();
  }

  // ---- Formats, size, example ----

  function applyFormat(format: FormatId): void {
    const block = rect;
    const entries: { row: number; col: number; format: FormatId }[] = [];
    for (let r = block.top; r <= block.bottom; r++) {
      for (let c = block.left; c <= block.right; c++) entries.push({ row: r, col: c, format });
    }
    remember({ cells: [], formats: setFormats(entries) });
    void tell(t.formatApplied.replace("{format}", t.formats[format]).replace("{range}", rectName(block)));
  }

  function grow(addRows: number, addCols: number): void {
    const nextRows = Math.min(rows + addRows, MAX_ROWS);
    const nextCols = Math.min(cols + addCols, MAX_COLS);
    if (nextRows === rows && nextCols === cols) {
      announce(
        t.sizeLimit
          .replace("{rows}", String(MAX_ROWS))
          .replace("{cols}", String(MAX_COLS))
          .replace("{c}", columnName(MAX_COLS - 1)),
      );
      return;
    }
    const added = addRows > 0;
    rows = nextRows;
    cols = nextCols;
    redraw();
    touch();
    announce(
      added
        ? t.rowsAdded.replace("{n}", String(rows))
        : t.colAdded.replace("{c}", columnName(cols - 1)),
      "ok",
    );
  }

  function fillExample(): void {
    const entries = Object.entries(t.exampleCells).map(([name, raw]) => ({ ...parseCellName(name)!, raw }));
    rows = Math.max(rows, 6);
    cols = Math.max(cols, 2);
    // One action: «Deshacer» takes the whole example away.
    const typed = setCells(entries);
    const money = [1, 2, 3, 4, 5].map((row) => ({ row, col: 1, format: "currency" as const }));
    remember({ cells: typed, formats: setFormats(money) });
    redraw();
    select({ row: 5, col: 1 }, false);
    announce(t.exampleDone, "ok");
    void focusActive();
  }

  // ---- Exporting ----

  function source(): SheetSource {
    return {
      title: title.trim() || t.untitled,
      cells,
      formats,
      get: (row, col) => engine!.get(row, col),
    };
  }

  async function exported(work: () => Promise<string | null>): Promise<void> {
    if (mode !== "nav") commit();
    try {
      const saved = await work();
      if (!saved) return;
      savedFile = saved;
      announce(es.editor.exported.replace("{path}", phone ? fileNameOf(saved) : saved), "ok");
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  /** The button goes away, so the focus goes back to the grid. */
  function closeNotes(): void {
    importNotes = [];
    void focusActive();
  }

  function saveCsv(): void {
    csvOpen = false;
    const options = { separator: csvSeparator, bom: csvBom };
    void exported(() => exportCsv(source(), options));
  }

  // ---- Leaving ----

  function askLeave(kind: "back" | "window"): void {
    leaveKind = kind;
    leaveSaid = "";
    leaveOpen = true;
  }

  async function back(): Promise<void> {
    if (mode !== "nav") commit();
    if (await autosave.flush()) onclose();
    else askLeave("back");
  }

  async function saveNow(): Promise<boolean> {
    if (mode !== "nav") commit();
    sayNextSave = true;
    autosave.touch();
    return autosave.flush();
  }

  /** True once the sheet is in its new file (false if cancelled or failed). */
  async function saveAs(): Promise<boolean> {
    try {
      if (mode !== "nav") commit();
      await autosave.flush();
      // The copy is another sheet: its own id, so its automatic copies are its own.
      const copy = { ...snapshot(), id: crypto.randomUUID() };
      const result = await saveDocAs(serializeSheet(copy));
      if (!result) return false;
      id = copy.id;
      path = result.path;
      announce(es.editor.exported.replace("{path}", result.path), "ok");
      await autosave.flush();
      return true;
    } catch (e) {
      announce(errorMessage(e), "error");
      return false;
    }
  }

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
      leaveSaid = "";
      await tick();
      leaveSaid = `${es.editor.leave.failedAgain} ${saveError}`;
      return false;
    });
  }

  function leaveWithoutSaving(): void {
    autosave.discard();
    leaveNow();
  }

  function onKeydown(event: KeyboardEvent): void {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
    const letter = event.key.toLowerCase();
    const target = event.target as HTMLElement;
    if (letter === "s") {
      event.preventDefault();
      void saveNow();
    } else if ((letter === "z" || letter === "y") && engine && !target.closest("input, textarea")) {
      // In a text box, Ctrl+Z undoes its own typing. Ctrl+Shift+Z also redoes.
      event.preventDefault();
      travel(letter === "z" && !event.shiftKey);
      if (target.closest("[role='grid']")) void focusActive();
    }
  }

  const statusText = $derived(es.editor.status[status]);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="screen" class:easy onkeydown={onKeydown}>
  <h2 class="sr-only">{title || t.untitled}</h2>
  <div class="topbar">
    <Button onclick={back}>
      <span aria-hidden="true">←</span>
      {es.editor.back}
    </Button>
    <label class="title">
      <span class="field-label">{t.sheetTitle}</span>
      <input
        type="text"
        bind:value={title}
        oninput={touch}
        placeholder={t.untitled}
        autocomplete="off"
        maxlength="200"
      />
    </label>
    <p class="save" data-status={status}>
      <span aria-hidden="true">{status === "saved" ? "✓" : status === "error" ? "⚠" : "…"}</span>
      {statusText}
    </p>
    {#if status === "error"}
      <Button onclick={() => void saveNow()}>{es.editor.status.retry}</Button>
    {/if}
  </div>
  <p class="sr-only" role="status" aria-atomic="true">{live}</p>
  <div class="save-error" role="alert">
    {#if status === "error" && saveError}<p>{saveError}</p>{/if}
  </div>

  <!-- The live region is always there, so the notes are read when they appear. -->
  <div class:notes={importNotes.length > 0}>
    <div role="status">
      {#if importNotes.length > 0}
        <h3>{t.imported.title}</h3>
        <ul>
          {#each importNotes as note (note)}<li>{note}</li>{/each}
        </ul>
      {/if}
    </div>
    {#if importNotes.length > 0}
      <Button onclick={closeNotes}>{t.imported.close}</Button>
    {/if}
  </div>

  {#if loadFailed}
    <p class="problem" role="alert"><span aria-hidden="true">⚠</span> {t.loadFailed}</p>
  {:else if !engine}
    <p role="status">{t.loading}</p>
  {:else}
    {#snippet undoButtons()}
      <div class="buttons" role="group" aria-label={t.undoLabel}>
        <button
          type="button"
          class="btn tool"
          aria-disabled={!canUndo}
          aria-keyshortcuts="Control+Z"
          onclick={() => travel(true)}><span aria-hidden="true">↶</span> {t.undo}</button
        >
        <button
          type="button"
          class="btn tool"
          aria-disabled={!canRedo}
          aria-keyshortcuts="Control+Y"
          onclick={() => travel(false)}><span aria-hidden="true">↷</span> {t.redo}</button
        >
      </div>
    {/snippet}
    {#snippet clipboardAndFormat()}
      <div class="buttons" role="group" aria-label={t.clipboardLabel}>
        <button type="button" class="btn tool" aria-keyshortcuts="Control+C" onclick={() => void copyButton(false)}
          >{t.copy}</button
        >
        <button type="button" class="btn tool" aria-keyshortcuts="Control+X" onclick={() => void copyButton(true)}
          >{t.cut}</button
        >
        <button type="button" class="btn tool" aria-keyshortcuts="Control+V" onclick={() => void pasteButton()}
          >{t.paste}</button
        >
      </div>
      <label class="format">
        <span>{t.formatsLabel}</span>
        <select
          class="control"
          aria-describedby="{uid}-formats-hint"
          value={activeFormat}
          onchange={(e) => applyFormat(e.currentTarget.value as FormatId)}
        >
          {#each FORMAT_IDS as format (format)}<option value={format}>{t.formats[format]}</option>{/each}
        </select>
      </label>
      <span class="sr-only" id="{uid}-formats-hint">{t.formatsHint}</span>
    {/snippet}

    {#if easy}
      <div class="tools easy-tools">
        <button type="button" class="btn btn-primary" onclick={() => void addLine()}
          ><span aria-hidden="true">+</span> {t.easy.addLine}</button
        >
        <button type="button" class="btn" onclick={() => void removeLine()}>{t.easy.removeLine}</button>
        <button type="button" class="btn" onclick={() => void addUp()}>{t.easy.addUp}</button>
        <button type="button" class="btn" aria-disabled={!canUndo} aria-keyshortcuts="Control+Z" onclick={() => travel(true)}
          ><span aria-hidden="true">↶</span> {t.undo}</button
        >
        {#if filled > 0}
          <button type="button" class="btn" onclick={() => (listOpen = true)}>{t.toDocument.button}</button>
        {/if}
      </div>
    {:else}
      <div class="tools">
        {@render undoButtons()}
        {@render clipboardAndFormat()}
      </div>
    {/if}
    <!-- Closed on phones, so that the grid is on the first screen. -->
    <details class="more" open={!phone && !easy}>
      <summary>{easy ? t.easy.more : t.moreTools}</summary>
      {#if easy}
        <div class="tools">
          {@render undoButtons()}
          {@render clipboardAndFormat()}
        </div>
      {/if}
      <div class="buttons">
        <button type="button" class="btn tool" onclick={() => void saveAs()}>{phone ? t.saveCopy : t.saveAs}</button>
        <button type="button" class="btn tool" onclick={() => (backupsOpen = true)}>{t.backups}</button>
        <button
          type="button"
          class="btn tool"
          aria-describedby="{uid}-export-hint"
          onclick={() => void exported(() => exportXlsx(source()))}>{t.exportXlsx}</button
        >
        <button type="button" class="btn tool" aria-describedby="{uid}-export-hint" onclick={() => (csvOpen = true)}
          >{t.exportCsv}</button
        >
        <button type="button" class="btn tool" onclick={() => grow(10, 0)}>{t.addRows}</button>
        <button type="button" class="btn tool" onclick={() => grow(0, 1)}>{t.addCol}</button>
        {#if !easy && filled > 0}
          <button type="button" class="btn tool" onclick={() => (listOpen = true)}>{t.toDocument.button}</button>
        {/if}
        <button type="button" class="btn tool" onclick={() => setMode(!easy)}>{easy ? t.easy.toExcel : t.easy.toEasy}</button>
      </div>
      <span class="hint" id="{uid}-export-hint">{t.exportHint}</span>
    </details>

    {#if savedFile}
      <SavedFile
        path={savedFile}
        folder={false}
        {phone}
        onclose={() => {
          savedFile = "";
          void focusActive();
        }}
      />
    {/if}

    {#if filled === 0}
      <section class="empty" aria-labelledby="{uid}-empty">
        {#if easy}
          {@const ready = starters()}
          <h3 id="{uid}-empty">{t.easy.startTitle}</h3>
          <p>{t.easy.startIntro}</p>
          <div class="starters">
            <Button big onclick={() => fillStarter(ready.expenses)}>{t.easy.starters.expenses.name}</Button>
            <Button big onclick={() => fillStarter(ready.materials)}>{t.easy.starters.materials.name}</Button>
            <Button big onclick={() => fillStarter(ready.hours)}>{t.easy.starters.hours.name}</Button>
          </div>
        {:else}
          <h3 id="{uid}-empty">{t.emptyTitle}</h3>
          <p>{t.emptyIntro}</p>
          <Button onclick={fillExample}>{t.example}</Button>
        {/if}
      </section>
    {/if}

    {#if easy}
      <div class="here">
        {#if calculated}
          <p class="place">{activePlace}</p>
          <p class="result">{activeView.error ? "" : activeView.text || "—"}</p>
          <p>{activeFormula}</p>
        {:else}
          <label class="place" for="{uid}-formula">{activePlace}</label>
          <input
            bind:this={barInput}
            id="{uid}-formula"
            type="text"
            autocomplete="off"
            spellcheck="false"
            enterkeyhint="next"
            placeholder={t.easy.write}
            value={barValue}
            aria-describedby="{uid}-write"
            oninput={onBarInput}
            onkeydown={onBarKey}
            onblur={onEditBlur}
          />
          <p id="{uid}-write" class="hint">{t.easy.writeHint}</p>
        {/if}
        {#if activeView.error}
          <p class="problem"><span aria-hidden="true">⚠</span> {errorExplanation(activeView.error.type)}</p>
        {/if}
      </div>
    {:else}
      <div class="bar">
        <div class="box">
          <label class="field-label" for="{uid}-box">{t.cellBox}</label>
          <input
            id="{uid}-box"
            type="text"
            autocomplete="off"
            spellcheck="false"
            value={boxText ?? rectName(rect)}
            aria-invalid={boxError ? true : undefined}
            aria-describedby={boxError ? `${uid}-box-error` : `${uid}-box-hint`}
            oninput={(e) => (boxText = e.currentTarget.value)}
            onblur={() => (boxText = null)}
            onkeydown={onBoxKey}
          />
        </div>
        <div class="formula">
          <label class="field-label" for="{uid}-formula">
            {rectSize(rect) > 1
              ? t.contentRange.replace("{cell}", activeName).replace("{range}", rectName(rect))
              : t.content.replace("{cell}", activeName)}
          </label>
          <input
            id="{uid}-formula"
            type="text"
            autocomplete="off"
            spellcheck="false"
            value={barValue}
            aria-describedby={activeView.error ? `${uid}-problem` : undefined}
            oninput={onBarInput}
            onkeydown={onBarKey}
            onblur={onEditBlur}
          />
        </div>
      </div>
      <p id="{uid}-box-hint" class="hint box-hint">{t.cellBoxHint}</p>
      {#if boxError}
        <p id="{uid}-box-error" class="problem" role="alert"><span aria-hidden="true">⚠</span> {boxError}</p>
      {/if}
      {#if activeView.error}
        <p class="problem" id="{uid}-problem">
          <strong>{t.problemTitle.replace("{cell}", activeName)}.</strong>
          <span aria-hidden="true">⚠</span>
          {t.errorLine
            .replace("{code}", activeView.error.code)
            .replace("{explanation}", errorExplanation(activeView.error.type))}
        </p>
      {/if}
    {/if}

    <div class="scroller">
      <table
        bind:this={gridEl}
        role="grid"
        aria-label={t.grid
          .replace("{t}", title || t.untitled)
          .replace("{rows}", String(rows))
          .replace("{cols}", String(cols))}
        aria-describedby="{uid}-help"
        aria-multiselectable="true"
        aria-rowcount={rows + 1}
        aria-colcount={cols + 1}
        style:width="{3.5 + (easy ? 6 : 0) + cols * 7}rem"
        onkeydown={onGridKeydown}
        onpointerdown={onGridPointerdown}
        onclick={onGridClick}
        ondblclick={onGridDblclick}
        {@attach clipboardKeys}
      >
        <colgroup>
          <col style:width="3.5rem" />
          {#each colNames as name, c (name)}<col style:width={easy && c === 0 ? "13rem" : "7rem"} />{/each}
        </colgroup>
        <thead>
          <tr>
            <th scope="col" class="corner"><span class="sr-only">{t.corner}</span></th>
            {#each colNames as name, c (c)}
              <th scope="col" class:on={c >= rect.left && c <= rect.right}>{name}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each views as line, r (r)}
            {@const mark = marks[r] ?? NO_MARK}
            <tr class:titles={easy && r === 0 && hasTitles}>
              <th scope="row" class:on={mark.from >= 0}>{r + 1}</th>
              {#each line as view, c (c)}
                {@const picked = c >= mark.from && c <= mark.to}
                <td
                  role="gridcell"
                  data-r={r}
                  data-c={c}
                  tabindex={c === mark.active ? 0 : -1}
                  aria-selected={picked}
                  aria-label={c === mark.active && mark.label ? mark.label : undefined}
                  class:active={c === mark.active}
                  class:picked
                  class:is-error={view.error}
                  style:text-align={view.align}
                >
                  {#if c === mark.edit}
                    <input
                      class="cell-input"
                      type="text"
                      autocomplete="off"
                      spellcheck="false"
                      aria-label={t.editing.replace("{cell}", activeName)}
                      bind:value={draft}
                      onkeydown={onCellInputKey}
                      onblur={onEditBlur}
                      {@attach atEnd}
                    />
                  {:else}
                    {#if view.error}<span class="warn" aria-hidden="true">⚠</span>{/if}{view.text}
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <!-- Below the grid so that phones see the grid sooner; the grid is described by it. -->
    <p id="{uid}-help" class="hint">{easy ? t.easy.help : `${t.help} ${t.helpTouch}`}</p>
    {#if path}<p class="hint path">{t.savedIn.replace("{path}", path)}</p>{/if}
  {/if}
</div>

<Dialog bind:open={listOpen} title={t.toDocument.title}>
  <p>{t.toDocument.intro}</p>
  <div class="starters">
    <Button big onclick={() => void makeDocument("presupuesto")}>{es.facturas.kinds.presupuesto}</Button>
    <Button big onclick={() => void makeDocument("albaran")}>{es.facturas.kinds.albaran}</Button>
    <Button big onclick={() => void makeDocument("factura")}>{es.facturas.kinds.factura}</Button>
  </div>
</Dialog>

<BackupsDialog bind:open={backupsOpen} docId={id} onrestore={restore} />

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
    <Button busy={leaveBusy} onclick={() => void leaveAfter(saveAs)}>{phone ? t.saveCopy : t.saveAs}</Button>
    <Button variant="danger" busy={leaveBusy} onclick={leaveWithoutSaving}>{es.editor.leave.discard}</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={csvOpen} title={t.csv.title} describedby="{uid}-csv-intro" closeLabel={t.csv.cancel}>
  <p id="{uid}-csv-intro">{t.csv.intro}</p>
  <fieldset class="choices">
    <legend>{t.csv.separator}</legend>
    <label class="choice"><input type="radio" value=";" bind:group={csvSeparator} /> {t.csv.semicolon}</label>
    <label class="choice"><input type="radio" value="," bind:group={csvSeparator} /> {t.csv.comma}</label>
  </fieldset>
  <fieldset class="choices">
    <legend>{t.csv.encoding}</legend>
    <label class="choice"><input type="radio" value={true} bind:group={csvBom} /> {t.csv.bom}</label>
    <label class="choice"><input type="radio" value={false} bind:group={csvBom} /> {t.csv.noBom}</label>
  </fieldset>
  {#snippet actions()}
    <Button variant="primary" onclick={saveCsv}>{t.csv.save}</Button>
  {/snippet}
</Dialog>

<style>
  .notes {
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--border);
    border-left-width: 6px;
    border-radius: var(--radius);
  }
  .notes h3 {
    margin: 0;
    font-size: 1rem;
  }
  .notes ul {
    margin: var(--space-1) 0 var(--space-2);
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    margin: 0 0 var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  legend {
    font-weight: 700;
    padding: 0 var(--space-1);
  }
  .screen {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }
  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }
  .title {
    display: flex;
    flex: 1 1 14rem;
    flex-direction: column;
    gap: 0.125rem;
  }
  .field-label {
    font-size: 0.8125rem;
    font-weight: 600;
    color: var(--text-muted);
  }
  input[type="text"]:not(.cell-input) {
    width: 100%;
    min-height: var(--target);
    padding: var(--space-1) var(--space-2);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .title input {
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
  .save-error p {
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
  }
  .format {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    font-weight: 600;
  }
  .format select {
    min-height: 2.25rem;
    width: auto;
    padding: var(--space-1) var(--space-2);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .more summary {
    min-height: var(--target);
    padding: var(--space-2) 0;
    font-weight: 600;
    cursor: pointer;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }
  .tool {
    min-height: 2.25rem;
    padding: var(--space-1) var(--space-2);
    font-weight: 600;
  }
  /* Nothing to undo: still focusable (it says so when pressed), dashed and greyed. */
  .tool[aria-disabled="true"] {
    border-style: dashed;
    color: var(--text-muted);
  }
  .hint {
    margin: 0;
    font-size: 0.875rem;
    color: var(--text-muted);
  }
  .path {
    overflow-wrap: anywhere;
  }

  .empty {
    padding: var(--space-3);
    border: 2px dashed var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .empty h3 {
    margin: 0 0 var(--space-1);
    font-size: 1.125rem;
  }
  .empty p {
    margin: 0 0 var(--space-2);
  }

  .problem {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--danger);
    border-radius: var(--radius);
    background: var(--surface);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }
  .box,
  .formula {
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
    min-width: 0;
  }
  .box {
    flex: 0 1 8rem;
  }
  .formula {
    flex: 1 1 16rem;
  }
  .formula input {
    font-family: ui-monospace, "Liberation Mono", monospace;
  }

  .scroller {
    max-height: 65vh;
    overflow: auto;
    border: 2px solid var(--border);
    border-radius: var(--radius);
  }
  /* Fixed layout: the browser does not measure every cell again when the
     selection moves (a big sheet on a phone stays quick). */
  table {
    table-layout: fixed;
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }
  thead th {
    width: 7rem;
  }
  thead th.corner {
    width: 3.5rem;
  }
  th,
  td {
    height: 2.25rem;
    padding: 0 var(--space-2);
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
    /* Keeps the focused cell out from under the sticky headers. */
    scroll-margin: 2.75rem 2.5rem 0.5rem 3.5rem;
  }
  td {
    overflow: hidden;
    text-overflow: ellipsis;
    background: var(--bg);
    cursor: cell;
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
  }
  .corner {
    left: 0;
    z-index: 2;
  }
  /* The row and column of the selection: inverted colours and underlined
     (not bolder: a wider text would lay the whole table out again). */
  th.on {
    background: var(--primary);
    color: var(--on-primary);
    text-decoration: underline 3px;
    text-underline-offset: 0.2em;
  }
  /* Not only a lighter background: a frame of 3:1 contrast (WCAG 1.4.11). */
  td.picked {
    background: var(--surface-2);
    box-shadow: inset 0 0 0 2px var(--primary);
  }
  /* The active cell keeps a thick frame even when the focus is in the formula bar. */
  td.active {
    outline: 3px solid var(--primary);
    outline-offset: -3px;
  }
  td.active:focus,
  td.active:focus-within {
    outline: 4px solid var(--focus);
    outline-offset: -4px;
  }
  td.is-error {
    font-weight: 700;
    color: var(--danger);
  }
  .warn {
    margin-right: 0.25em;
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
  /* Easy mode: bigger, without the row of letters, and the titles in bold. */
  .easy {
    font-size: 1.125rem;
  }
  .easy thead {
    display: none;
  }
  .easy :is(th, td) {
    height: 2.75rem;
  }
  .easy .titles td {
    background: var(--surface-2);
    font-weight: 700;
  }
  .starters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .here {
    padding: var(--space-3);
    border: 2px solid var(--primary);
    border-radius: var(--radius);
  }
  .here p {
    margin: 0;
  }
  .place {
    display: block;
    font-size: 1.25rem;
    font-weight: 700;
  }
  .here .result {
    font-size: 1.75rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  /* Phone: the cell box and its content share a row, and their hint is only read out. */
  @media (max-width: 40rem) {
    .bar {
      flex-wrap: nowrap;
    }
    .box {
      flex: 0 0 5.5rem;
    }
    .formula {
      flex: 1 1 0;
    }
    .box-hint {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
</style>
