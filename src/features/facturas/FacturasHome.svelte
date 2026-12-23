<!--
  Home of "Facturas y albaranes". "Nueva factura" comes first and is the
  largest button; the other actions follow, then the latest documents.
-->
<script lang="ts" module>
  export type HomeTarget = "clients" | "catalogue" | "documents" | "templates" | "notes";
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { listDocuments } from "../../lib/api/facturas";
  import { moneySummary, pendingNotes, type MoneySummary } from "../../lib/api/tools";
  import type { DocKind, DocumentSummary } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Icon from "../../lib/ui/Icon.svelte";
  import TalonarioLine from "../sync/TalonarioLine.svelte";
  import DocumentTable from "./DocumentTable.svelte";

  interface Props {
    oncreate: (kind: DocKind) => void;
    onopen: (id: string) => void;
    onnavigate: (target: HomeTarget) => void;
    /** Open the list with the invoices still to be paid, or those past their date. */
    onmoney?: (show: "pending" | "overdue") => void;
  }

  let { oncreate, onopen, onnavigate, onmoney }: Props = $props();
  const f = es.facturas;
  const RECENT = 5;
  let recent = $state<DocumentSummary[]>([]);
  let money = $state<MoneySummary | null>(null);
  /** Delivery notes still to be invoiced. */
  let notes = $state(0);

  const plural = (texts: { one: string; many: string }, n: number) =>
    n === 1 ? texts.one : texts.many.replace("{n}", String(n));

  onMount(async () => {
    try {
      recent = (await listDocuments()).slice(0, RECENT);
    } catch {
      recent = []; // Outside the installed app: nothing to list.
    }
    money = await moneySummary().catch(() => null);
    notes = (await pendingNotes().catch(() => [])).reduce((sum, client) => sum + client.notes.length, 0);
  });
</script>

<section aria-labelledby="facturas-title">
  <h2 id="facturas-title" tabindex="-1">{f.title}</h2>

  <!-- Three sheets of an invoice book: the stub with its colour, the holes, the sheet. -->
  <div class="book">
    <button type="button" class="leaf new" onclick={() => oncreate("factura")}>
      <span class="stub"><Icon name="add" size={2.25} stroke={3} /></span>
      <span class="words">{f.newInvoice}</span>
    </button>
    <button type="button" class="leaf quote" onclick={() => oncreate("presupuesto")}>
      <span class="stub"><Icon name="quote" size={1.625} /></span>
      <span class="words">{f.newQuote}</span>
    </button>
    <button type="button" class="leaf note" onclick={() => oncreate("albaran")}>
      <span class="stub"><Icon name="note" size={1.625} /></span>
      <span class="words">{f.newDeliveryNote}</span>
    </button>
  </div>

  <ul class="places">
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("documents")}>
        <Icon name="documents" />{f.allDocuments}
      </button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("clients")}>
        <Icon name="clients" />{f.clients}
      </button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("catalogue")}>
        <Icon name="prices" />{f.catalogue}
      </button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("templates")}>
        <Icon name="template" />{f.templates}
      </button>
    </li>
  </ul>

  {#if money && (money.pending_count > 0 || money.quarter_count > 0)}
    <section class="money" aria-label={f.money.title}>
      <button type="button" class="figure" onclick={() => onmoney?.("pending")}>
        <span>{f.money.pending}</span>
        <strong>{formatEuros(money.pending_cents)}</strong>
        <span class="detail">{plural(f.money.invoices, money.pending_count)}</span>
      </button>
      {#if money.overdue_count > 0}
        <button type="button" class="figure overdue" onclick={() => onmoney?.("overdue")}>
          <span class="late"><Icon name="warn" size={1.125} /> {f.money.overdue}</span>
          <strong>{formatEuros(money.overdue_cents)}</strong>
          <span class="detail">{plural(f.money.overdueInvoices, money.overdue_count)}</span>
        </button>
      {/if}
      <p class="figure">
        <span>{f.money.quarter}</span>
        <strong>{formatEuros(money.quarter_base_cents)}</strong>
        <span class="detail">{f.money.noVat.replace("{iva}", formatEuros(money.quarter_iva_cents))}</span>
      </p>
    </section>
  {/if}
  {#if notes > 0}
    <button type="button" class="notes" onclick={() => onnavigate("notes")}>
      <Icon name="note" size={1.5} />
      <span>{plural(f.money.notes, notes)}</span>
      <Icon name="go" />
    </button>
  {/if}

  <TalonarioLine />

  <h3>{f.recent}</h3>
  <DocumentTable caption={f.recent} hideCaption rows={recent} {onopen} empty={f.noDocuments} />
</section>

<style>
  .book {
    display: grid;
    grid-template-columns: 1.7fr 1fr 1fr;
    align-items: stretch;
    gap: var(--space-3);
    margin-bottom: var(--space-4);
  }
  .leaf {
    --hole: 0.4375rem;
    display: grid;
    grid-template-columns: 4rem minmax(0, 1fr);
    min-height: 7.5rem;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--bg);
    font-size: 1.3125rem;
    font-weight: 700;
    line-height: 1.2;
    text-align: start;
    cursor: pointer;
  }
  .leaf:active {
    transform: translateY(2px);
  }
  .stub {
    position: relative;
    display: grid;
    place-items: center;
    border-radius: calc(var(--radius-sheet) - 1px) 0 0 calc(var(--radius-sheet) - 1px);
    background: var(--kind);
    color: var(--on-kind);
  }
  /* The holes where the sheet is torn from the stub: the page is seen through them. */
  .stub::after {
    content: "";
    position: absolute;
    inset-block: 0;
    inset-inline-end: calc(var(--hole) / -2);
    width: var(--hole);
    background: radial-gradient(circle, var(--surface) calc(var(--hole) / 2 - 0.5px), transparent calc(var(--hole) / 2))
      center / var(--hole) calc(var(--hole) * 1.9) round;
  }
  .words {
    align-self: center;
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
    overflow-wrap: anywhere;
  }
  .quote {
    --kind: var(--quote);
  }
  .note {
    --kind: var(--note);
  }
  .quote,
  .note {
    border-color: var(--line);
  }
  .quote:hover {
    background: var(--quote-bg);
  }
  .note:hover {
    background: var(--note-bg);
  }
  /* The invoice is the top of the pile: its pink and yellow copies show under it. */
  .new {
    --kind: var(--accent);
    --on-kind: var(--on-accent);
    grid-template-columns: 6rem minmax(0, 1fr);
    background: var(--primary);
    color: var(--on-primary);
    font-size: 2.125rem;
    font-weight: 800;
    letter-spacing: -0.015em;
    box-shadow:
      0 0.375rem 0 -1px var(--copy-1),
      0 0.75rem 0 -2px var(--copy-2);
  }
  .new:hover {
    background: var(--primary-hover);
  }
  .places {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0 0 var(--space-4);
    padding: 0;
    list-style: none;
  }
  .places .btn {
    min-height: 3.25rem;
  }

  /* One strip with the money, like the foot of an invoice. */
  .money {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    gap: 1px;
    margin-bottom: var(--space-3);
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-sheet);
    background: var(--line);
  }
  .figure {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    margin: 0;
    padding: var(--space-3) var(--space-4);
    border: 0;
    background: var(--bg);
    font-weight: 600;
    line-height: 1.35;
    text-align: start;
  }
  button.figure {
    cursor: pointer;
  }
  button.figure:hover {
    background: var(--surface-2);
  }
  .money :focus-visible {
    outline-offset: -4px;
  }
  .figure strong {
    font-size: 2.125rem;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.2;
    font-variant-numeric: tabular-nums;
  }
  .detail {
    color: var(--text-muted);
    font-size: 1rem;
    font-weight: 400;
  }
  .overdue,
  .overdue .detail {
    color: var(--warn);
  }
  .figure.overdue {
    background: var(--warn-bg);
  }
  .late {
    display: inline-flex;
    align-items: center;
    gap: 0.375em;
  }

  .notes {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 3.5rem;
    margin-bottom: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: var(--note-bg);
    color: var(--note);
    font-weight: 650;
    text-align: start;
    cursor: pointer;
  }
  .notes:hover {
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  .notes span {
    flex: 1;
  }
  .notes :global(svg) {
    flex: none;
  }
  h3 {
    margin-top: var(--space-4);
    margin-bottom: var(--space-2);
  }

  @media (max-width: 62rem) {
    .book {
      grid-template-columns: 1fr 1fr;
    }
    .new {
      grid-column: 1 / -1;
      margin-bottom: 0.5rem;
    }
  }
  @media (max-width: 40rem) {
    .book {
      gap: var(--space-2);
      /* One column when the text is very large. */
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 9rem), 1fr));
    }
    .new {
      grid-template-columns: min(5rem, 24%) minmax(0, 1fr);
      font-size: 1.75rem;
      min-height: 6rem;
    }
    .new .words {
      padding-inline: var(--space-3) var(--space-2);
    }
    /* Very large text: the cross stays inside the stub. */
    .new .stub :global(svg) {
      max-width: 70%;
    }
    .quote,
    .note {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: 2.75rem 1fr;
      min-height: 6rem;
      font-size: 1.125rem;
    }
    .quote .stub,
    .note .stub {
      border-radius: calc(var(--radius-sheet) - 1px) calc(var(--radius-sheet) - 1px) 0 0;
    }
    .quote .stub::after,
    .note .stub::after {
      inset: auto 0 calc(var(--hole) / -2);
      width: auto;
      height: var(--hole);
      background-size: calc(var(--hole) * 1.9) var(--hole);
    }
    .quote .words,
    .note .words {
      padding: var(--space-3) var(--space-2) var(--space-2);
      text-align: center;
    }
    /* Two columns while they fit (one with very large text), so the latest
       documents are seen sooner. */
    .places {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
    }
    .places .btn {
      width: 100%;
      height: 100%;
      min-height: 4rem;
      justify-content: flex-start;
      gap: 0.5rem;
      padding: var(--space-2);
      border-color: var(--line);
      background: var(--bg);
      color: var(--text);
      font-size: 0.9375rem;
      text-align: start;
    }
    .places .btn:hover {
      background: var(--surface-2);
    }
    /* The drawing on a tile of its own. */
    .places .btn :global(svg) {
      box-sizing: content-box;
      padding: 0.4375rem;
      border-radius: 0.5rem;
      background: var(--surface-2);
      color: var(--primary-text);
    }
    .figure {
      padding: var(--space-2) var(--space-3);
    }
    .figure strong {
      font-size: 1.75rem;
    }
  }
</style>
