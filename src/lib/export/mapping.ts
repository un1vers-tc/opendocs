/**
 * Assisted template mapping (task 5.11, docs/PLANTILLAS.md): the user opens an
 * ordinary .docx, picks some text and a datum, and the tag (`{numero}`) is
 * written into `word/document.xml`; a table row becomes the lines loop.
 *
 * The body is edited as XML. A paragraph's text is the text of its own runs
 * (`w:t`, a tab is "\t", a line break "\n"); runs of nested paragraphs (text
 * boxes) belong to those. Before a change the runs of the paragraph are split
 * so that the chosen range is made of whole runs; those runs are replaced by
 * one run with the tag, in the format of the first chosen character. So a tag
 * never ends up split across runs, whatever Word did with the original text.
 */
import PizZip from "pizzip";
import { normalizeTag } from "./templateNeeds";

export const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const MC = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const XML_NS = "http://www.w3.org/XML/1998/namespace";
const DOCUMENT = "word/document.xml";
/** Bookmarks added to the preview copy only: `odx_p_<paragraph index>`. */
export const PREVIEW_MARK = "odx_p_";
const LOOP = "lineas";
const DECLARATION = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';

/** Run content that is text: `w:t`, tab and line breaks. */
const TEXT_PARTS = new Set(["t", "tab", "br", "cr"]);

export type MappingProblem = "range" | "loop_exists" | "not_a_row" | "xml";

export class MappingError extends Error {
  readonly code: MappingProblem;
  constructor(code: MappingProblem) {
    super(code);
    this.name = "MappingError";
    this.code = code;
  }
}

/** Where a paragraph sits, for the list that replaces the preview. */
export interface ParagraphInfo {
  index: number;
  text: string;
  /** 1-based table, row and cell numbers when it is inside a table. */
  cell: { table: number; row: number; cell: number } | null;
}

export interface RowInfo {
  index: number;
  /** 1-based table and row numbers. */
  table: number;
  row: number;
  cells: string[];
}

/** What goes into each cell of the lines row. */
export type CellChoice = "keep" | "descripcion" | "cantidad" | "unidad" | "cantidad_unidad" | "precio" | "importe";

const CELL_TEXT: Record<Exclude<CellChoice, "keep">, string> = {
  descripcion: "{descripcion}",
  cantidad: "{cantidad}",
  unidad: "{unidad}",
  cantidad_unidad: "{cantidad} {unidad}",
  precio: "{precio}",
  importe: "{importe}",
};

const isW = (node: Node | null, name: string): node is Element =>
  node?.nodeType === 1 && (node as Element).namespaceURI === W && (node as Element).localName === name;

function nearest(node: Node, name: string): Element | null {
  for (let at = node.parentNode; at; at = at.parentNode) if (isW(at, name)) return at;
  return null;
}

function insideFallback(node: Node): boolean {
  for (let at = node.parentNode; at; at = at.parentNode) {
    if (at.nodeType === 1 && (at as Element).namespaceURI === MC && (at as Element).localName === "Fallback") return true;
  }
  return false;
}

interface Piece {
  run: Element;
  /** The text content element, or null for a run with no text (picture, field mark…). */
  part: Element | null;
  start: number;
  text: string;
}

function partText(part: Element): string {
  if (part.localName === "t") return part.textContent ?? "";
  return part.localName === "tab" ? "\t" : "\n";
}

function setText(t: Element, text: string): void {
  t.textContent = text;
  t.setAttributeNS(XML_NS, "xml:space", "preserve");
}

/** The text of a cell or row: its paragraphs joined with spaces. */
function joined(paragraphs: string[]): string {
  return paragraphs.map((p) => p.trim()).filter(Boolean).join(" ");
}

export class TemplateMap {
  private readonly zip: PizZip;
  private dom: XMLDocument;
  private readonly undoStack: string[] = [];

  /** `bytes` must be a .docx already checked by `prepareTemplate`. */
  constructor(bytes: Uint8Array) {
    this.zip = new PizZip(bytes);
    this.dom = TemplateMap.parse(this.zip.file(DOCUMENT)?.asText() ?? "");
  }

  private static parse(xml: string): XMLDocument {
    const dom = new DOMParser().parseFromString(xml, "application/xml");
    if (dom.getElementsByTagName("parsererror").length > 0 || !dom.documentElement) throw new MappingError("xml");
    return dom;
  }

  private body(): Element {
    const body = this.dom.getElementsByTagNameNS(W, "body")[0];
    if (!body) throw new MappingError("xml");
    return body;
  }

  /** Every editable paragraph, in document order (text-box copies for old Word left out). */
  private paragraphElements(): Element[] {
    return Array.from(this.body().getElementsByTagNameNS(W, "p")).filter((p) => !insideFallback(p));
  }

  private rowElements(): Element[] {
    return Array.from(this.body().getElementsByTagNameNS(W, "tr")).filter((tr) => !insideFallback(tr));
  }

  /** The runs of `p` (not of nested paragraphs), each split so it holds one content element. */
  private pieces(p: Element): Piece[] {
    const runs = Array.from(p.getElementsByTagNameNS(W, "r")).filter((r) => nearest(r, "p") === p);
    const out: Piece[] = [];
    let offset = 0;
    for (const run of runs) {
      for (const single of this.splitRun(run)) {
        const part = Array.from(single.children).find((c) => c.namespaceURI === W && TEXT_PARTS.has(c.localName)) ?? null;
        const text = part ? partText(part) : "";
        out.push({ run: single, part, start: offset, text });
        offset += text.length;
      }
    }
    return out;
  }

  /** Splits a run with several content elements into one run per element (same format). */
  private splitRun(run: Element): Element[] {
    const props = Array.from(run.children).find((c) => isW(c, "rPr")) ?? null;
    const content = Array.from(run.children).filter((c) => c !== props);
    if (content.length <= 1) return [run];
    const parent = run.parentNode;
    if (!parent) return [run];
    const out = content.map((child) => {
      const piece = this.dom.createElementNS(W, "w:r");
      if (props) piece.appendChild(props.cloneNode(true));
      piece.appendChild(child);
      parent.insertBefore(piece, run);
      return piece;
    });
    parent.removeChild(run);
    return out;
  }

  private textOf(p: Element): string {
    const runs = Array.from(p.getElementsByTagNameNS(W, "r")).filter((r) => nearest(r, "p") === p);
    return runs
      .flatMap((r) => Array.from(r.children).filter((c) => c.namespaceURI === W && TEXT_PARTS.has(c.localName)))
      .map(partText)
      .join("");
  }

  paragraphs(): ParagraphInfo[] {
    const tables = Array.from(this.body().getElementsByTagNameNS(W, "tbl")).filter((t) => !insideFallback(t));
    return this.paragraphElements().map((p, index) => {
      const tc = nearest(p, "tc");
      const tr = tc && nearest(tc, "tr");
      const tbl = tr && nearest(tr, "tbl");
      let cell: ParagraphInfo["cell"] = null;
      if (tc && tr && tbl) {
        const rows = Array.from(tbl.children).filter((c) => isW(c, "tr"));
        const cells = Array.from(tr.children).filter((c) => isW(c, "tc"));
        cell = { table: tables.indexOf(tbl) + 1, row: rows.indexOf(tr) + 1, cell: cells.indexOf(tc) + 1 };
      }
      return { index, text: this.textOf(p), cell };
    });
  }

  private cellsOf(tr: Element): Element[] {
    return Array.from(tr.children).filter((c) => isW(c, "tc"));
  }

  private cellParagraphs(tc: Element): Element[] {
    return Array.from(tc.getElementsByTagNameNS(W, "p")).filter((p) => nearest(p, "tc") === tc && !insideFallback(p));
  }

  rows(): RowInfo[] {
    const tables = Array.from(this.body().getElementsByTagNameNS(W, "tbl")).filter((t) => !insideFallback(t));
    return this.rowElements().map((tr, index) => {
      const tbl = nearest(tr, "tbl");
      const rows = tbl ? Array.from(tbl.children).filter((c) => isW(c, "tr")) : [];
      return {
        index,
        table: tbl ? tables.indexOf(tbl) + 1 : 0,
        row: rows.indexOf(tr) + 1,
        cells: this.cellsOf(tr).map((tc) => joined(this.cellParagraphs(tc).map((p) => this.textOf(p)))),
      };
    });
  }

  private remember(): void {
    this.undoStack.push(new XMLSerializer().serializeToString(this.dom));
  }

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  undo(): void {
    const previous = this.undoStack.pop();
    if (previous !== undefined) this.dom = TemplateMap.parse(previous);
  }

  /** Writes the tag `{tag}` in place of characters `start`…`end` of paragraph `index`. */
  insertTag(index: number, start: number, end: number, tag: string): void {
    const p = this.paragraphElements()[index];
    if (!p) throw new MappingError("range");
    this.remember();
    try {
      this.replace(p, start, end, `{${tag}}`);
    } catch (error) {
      this.undo();
      throw error;
    }
  }

  /**
   * Replaces characters `start`…`end` of paragraph `p` with `text` in one run.
   * The new run takes the format of the first replaced character (or of the
   * text right after an insertion point, else of the paragraph mark).
   */
  private replace(p: Element, start: number, end: number, text: string): void {
    const length = this.textOf(p).length;
    if (!(Number.isInteger(start) && Number.isInteger(end) && 0 <= start && start <= end && end <= length)) {
      throw new MappingError("range");
    }
    this.splitAt(p, start);
    this.splitAt(p, end);
    const pieces = this.pieces(p);
    const chosen = pieces.filter((x) => x.part && x.text.length > 0 && x.start >= start && x.start + x.text.length <= end);
    const after = pieces.find((x) => x.part && x.start >= end && x.text.length > 0);
    const before = [...pieces].reverse().find((x) => x.part && x.start + x.text.length <= start && x.text.length > 0);
    const model = chosen[0] ?? after ?? before;
    const run = this.dom.createElementNS(W, "w:r");
    const props = model
      ? Array.from(model.run.children).find((c) => isW(c, "rPr"))
      : Array.from(p.children).find((c) => isW(c, "pPr"))?.getElementsByTagNameNS(W, "rPr")[0];
    if (props) {
      const copy = this.dom.createElementNS(W, "w:rPr");
      // The paragraph mark's own revision marks do not belong to a run.
      for (const child of Array.from(props.children)) if (!/^(ins|del|moveFrom|moveTo|rPrChange)$/.test(child.localName)) copy.appendChild(child.cloneNode(true));
      run.appendChild(copy);
    }
    const t = this.dom.createElementNS(W, "w:t");
    setText(t, text);
    run.appendChild(t);
    if (text.length > 0) {
      const anchor = chosen[0]?.run ?? after?.run;
      if (anchor?.parentNode) {
        anchor.parentNode.insertBefore(run, anchor);
      } else if (before?.run.parentNode) {
        before.run.parentNode.insertBefore(run, before.run.nextSibling);
      } else {
        p.appendChild(run);
      }
    }
    for (const piece of chosen) {
      const parent = piece.run.parentNode;
      parent?.removeChild(piece.run);
      // A link or tracked insertion left without runs is dropped too.
      if (parent && parent !== p && parent.nodeType === 1 && (parent as Element).children.length === 0) {
        parent.parentNode?.removeChild(parent);
      }
    }
  }

  /** Splits the `w:t` run that contains offset `at` (strictly inside) into two runs. */
  private splitAt(p: Element, at: number): void {
    const piece = this.pieces(p).find((x) => x.part?.localName === "t" && x.start < at && at < x.start + x.text.length);
    if (!piece?.part || !piece.run.parentNode) return;
    const cut = at - piece.start;
    const right = piece.run.cloneNode(true) as Element;
    const rightT = Array.from(right.children).find((c) => isW(c, "t"));
    if (!rightT) return;
    setText(piece.part, piece.text.slice(0, cut));
    setText(rightT, piece.text.slice(cut));
    piece.run.parentNode.insertBefore(right, piece.run.nextSibling);
  }

  /** Tag paths written in the body, the way `prepareTemplate` lists them (`lineas.importe`). */
  tags(): string[] {
    const found = new Set<string>();
    const open: string[] = [];
    const text = this.paragraphElements()
      .map((p) => this.textOf(p))
      .join("\n");
    for (const match of text.matchAll(/\{([#/^]?)([^{}]*)\}/g)) {
      const [, mark, raw] = match;
      const name = normalizeTag(raw ?? "");
      if (!name) continue;
      if (mark === "/") {
        const at = open.lastIndexOf(name);
        if (at >= 0) open.splice(at);
        continue;
      }
      found.add([...open, name].join("."));
      if (mark === "#" || mark === "^") open.push(name);
    }
    return [...found];
  }

  /** True when the body already has a `{#lineas}` loop. */
  hasLoop(): boolean {
    return this.tags().some((path) => path.split(".")[0] === LOOP);
  }

  /**
   * Turns row `index` into the lines loop: `{#lineas}` at the start of the
   * row, `{/lineas}` at its end, and each cell's text replaced as chosen. The
   * first row of the table becomes a repeating header row (accessibility) and,
   * if asked, the empty rows right below are removed.
   */
  setLoopRow(index: number, choices: CellChoice[], removeEmptyBelow: boolean): void {
    const tr = this.rowElements()[index];
    if (!tr) throw new MappingError("not_a_row");
    if (this.hasLoop()) throw new MappingError("loop_exists");
    const cells = this.cellsOf(tr);
    if (cells.length === 0) throw new MappingError("not_a_row");
    this.remember();
    try {
      cells.forEach((tc, i) => {
        const choice = choices[i] ?? "keep";
        if (choice === "keep") return;
        const [first, ...rest] = this.cellParagraphs(tc);
        if (!first) return;
        this.replace(first, 0, this.textOf(first).length, CELL_TEXT[choice]);
        // Other paragraphs of the cell go, unless they hold a picture or a field.
        for (const p of rest) {
          if (this.pieces(p).every((x) => x.part)) p.parentNode?.removeChild(p);
          else this.replace(p, 0, this.textOf(p).length, "");
        }
      });
      const firstP = this.cellParagraphs(cells[0] as Element)[0];
      const lastCell = this.cellParagraphs(cells[cells.length - 1] as Element);
      const lastP = lastCell[lastCell.length - 1];
      if (!firstP || !lastP) throw new MappingError("not_a_row");
      this.replace(firstP, 0, 0, `{#${LOOP}}`);
      const lastLength = this.textOf(lastP).length;
      this.replace(lastP, lastLength, lastLength, `{/${LOOP}}`);
      this.markHeader(tr);
      if (removeEmptyBelow) this.removeEmptyRowsAfter(tr);
    } catch (error) {
      this.undo();
      throw error;
    }
  }

  private markHeader(loopRow: Element): void {
    const tbl = nearest(loopRow, "tbl");
    const first = tbl && Array.from(tbl.children).find((c) => isW(c, "tr"));
    if (!first || first === loopRow) return;
    let trPr = Array.from(first.children).find((c) => isW(c, "trPr"));
    if (!trPr) {
      trPr = this.dom.createElementNS(W, "w:trPr");
      const exceptions = Array.from(first.children).find((c) => isW(c, "tblPrEx"));
      first.insertBefore(trPr, exceptions ? exceptions.nextSibling : first.firstChild);
    }
    if (!Array.from(trPr.children).some((c) => isW(c, "tblHeader"))) {
      trPr.appendChild(this.dom.createElementNS(W, "w:tblHeader"));
    }
  }

  private removeEmptyRowsAfter(tr: Element): void {
    for (let next = tr.nextSibling; next; ) {
      const following = next.nextSibling;
      if (isW(next, "tr")) {
        const row = next;
        const empty = this.cellsOf(row).every((tc) =>
          this.cellParagraphs(tc).every((p) => this.textOf(p).trim() === "" && this.pieces(p).every((x) => x.part)),
        );
        if (!empty) break;
        row.parentNode?.removeChild(row);
      } else if (next.nodeType === 1) {
        break;
      }
      next = following;
    }
  }

  xml(): string {
    const xml = new XMLSerializer().serializeToString(this.dom);
    return xml.startsWith("<?xml") ? xml : `${DECLARATION}${xml}`;
  }

  /** The .docx with the tags written so far. */
  bytes(): Uint8Array {
    this.zip.file(DOCUMENT, this.xml());
    return this.zip.generate({ type: "uint8array", compression: "DEFLATE" });
  }

  /**
   * A copy for the preview only: each paragraph starts with a bookmark named
   * `odx_p_<index>`, which docx-preview renders as `<span id="odx_p_<index>">`,
   * so a selection in the preview can be traced back to its paragraph.
   */
  previewBytes(): Uint8Array {
    const copy = TemplateMap.parse(this.xml());
    const paragraphs = Array.from(copy.getElementsByTagNameNS(W, "body")[0]?.getElementsByTagNameNS(W, "p") ?? []).filter(
      (p) => !insideFallback(p),
    );
    paragraphs.forEach((p, index) => {
      const start = copy.createElementNS(W, "w:bookmarkStart");
      start.setAttributeNS(W, "w:id", String(900000 + index));
      start.setAttributeNS(W, "w:name", `${PREVIEW_MARK}${index}`);
      const end = copy.createElementNS(W, "w:bookmarkEnd");
      end.setAttributeNS(W, "w:id", String(900000 + index));
      const props = Array.from(p.children).find((c) => isW(c, "pPr"));
      const at = props ? props.nextSibling : p.firstChild;
      p.insertBefore(start, at);
      p.insertBefore(end, at);
    });
    const zip = new PizZip(this.bytes());
    zip.file(DOCUMENT, new XMLSerializer().serializeToString(copy));
    return zip.generate({ type: "uint8array" });
  }
}

/**
 * Where the selected `selected` text is in a paragraph whose model text is
 * `text`: the occurrence closest to `near` (its offset as counted in the
 * preview, which may differ slightly). `null` if it is not there.
 */
export function locate(text: string, selected: string, near: number): { start: number; end: number } | null {
  if (selected === "") {
    const at = Math.max(0, Math.min(near, text.length));
    return { start: at, end: at };
  }
  let best: number | null = null;
  for (let at = text.indexOf(selected); at >= 0; at = text.indexOf(selected, at + 1)) {
    if (best === null || Math.abs(at - near) < Math.abs(best - near)) best = at;
  }
  return best === null ? null : { start: best, end: best + selected.length };
}

/** Text of the preview as the model counts it (a tab is rendered as an em space). */
export function previewText(text: string): string {
  return text.replace(/ /g, "\t").replace(/\r\n?/g, "\n");
}

const GUESSES: [RegExp, CellChoice][] = [
  [/descrip|concepto|trabajo|detalle|articulo|servicio/, "descripcion"],
  [/cant|uds|unidades|medicion|m2/, "cantidad_unidad"],
  [/^unidad|^ud\.?$/, "unidad"],
  [/precio|p\.\s*unit|tarifa/, "precio"],
  [/importe|total|subtotal/, "importe"],
];

/** A first guess for a cell from the title above it («Cantidad», «Importe»…). */
export function guessChoice(title: string): CellChoice {
  const plain = normalizeTag(title).replace(/_/g, " ");
  return GUESSES.find(([pattern]) => pattern.test(plain))?.[1] ?? "keep";
}
