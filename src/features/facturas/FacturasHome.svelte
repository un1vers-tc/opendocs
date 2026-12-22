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

  <div class="main-action">
    <button type="button" class="btn btn-primary btn-big new" onclick={() => oncreate("factura")}>
      <svg viewBox="0 0 24 24" width="32" height="32" aria-hidden="true" focusable="false">
        <path d="M12 4v16M4 12h16" stroke="currentColor" stroke-width="3" stroke-linecap="round" />
      </svg>
      {f.newInvoice}
    </button>
  </div>

  <ul class="actions">
    <li>
      <button type="button" class="btn" onclick={() => oncreate("presupuesto")}>{f.newQuote}</button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => oncreate("albaran")}>{f.newDeliveryNote}</button>
    </li>
    <li><button type="button" class="btn" onclick={() => onnavigate("clients")}>{f.clients}</button></li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("catalogue")}>{f.catalogue}</button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("documents")}>
        {f.allDocuments}
      </button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("templates")}>{f.templates}</button>
    </li>
  </ul>

  {#if money && (money.pending_count > 0 || money.quarter_count > 0)}
    <section class="money" aria-label={f.money.title}>
      <button type="button" class="btn figure" onclick={() => onmoney?.("pending")}>
        <span>{f.money.pending}</span>
        <strong>{formatEuros(money.pending_cents)}</strong>
        <span class="detail">{plural(f.money.invoices, money.pending_count)}</span>
      </button>
      {#if money.overdue_count > 0}
        <button type="button" class="btn figure overdue" onclick={() => onmoney?.("overdue")}>
          <span><span aria-hidden="true">⚠</span> {f.money.overdue}</span>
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
    <p>
      <button type="button" class="btn notes" onclick={() => onnavigate("notes")}>
        {plural(f.money.notes, notes)}
      </button>
    </p>
  {/if}

  <TalonarioLine />
  <p class="muted">{f.intro}</p>

  <h3>{f.recent}</h3>
  <DocumentTable caption={f.recent} hideCaption rows={recent} {onopen} empty={f.noDocuments} />
</section>

<style>
  .main-action {
    margin-bottom: var(--space-4);
  }
  .new {
    font-size: 1.625rem;
    min-height: 5rem;
    padding: var(--space-3) var(--space-5);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0 0 var(--space-4);
    padding: 0;
    list-style: none;
  }
  .money {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  .figure {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    margin: 0;
    padding: var(--space-3);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    text-align: start;
    font-weight: 600;
  }
  .figure strong {
    font-size: 1.75rem;
    font-variant-numeric: tabular-nums;
  }
  .detail {
    font-size: 1rem;
    font-weight: 400;
  }
  .overdue {
    color: var(--warn);
    border-color: var(--warn);
  }
  .notes {
    min-height: 3.5rem;
    font-size: 1.125rem;
  }
  .actions .btn {
    min-height: 3.5rem;
    font-size: 1.125rem;
  }
  @media (max-width: 40rem) {
    .new {
      width: 100%;
      padding-inline: var(--space-3);
    }
    /* Two columns while they fit (one with very large text), so the latest
       documents are seen sooner. */
    .actions {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
    }
    .actions .btn {
      height: 100%;
    }
  }
</style>
