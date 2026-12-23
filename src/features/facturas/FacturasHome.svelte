<!--
  Home of "Facturas y albaranes". "Nueva factura" comes first and is the
  largest button; the other actions follow, then the latest documents.
-->
<script lang="ts" module>
  export type HomeTarget = "clients" | "catalogue" | "documents" | "templates" | "notes";
</script>

<script lang="ts">
  import { isNarrow } from "../../lib/ui/narrow.svelte";
  import { onMount } from "svelte";
  import { listDocuments } from "../../lib/api/facturas";
  import { moneySummary, pendingNotes, type MoneySummary } from "../../lib/api/tools";
  import type { DocKind, DocumentSummary } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Icon, { type IconName } from "../../lib/ui/Icon.svelte";
  import TalonarioLine from "../sync/TalonarioLine.svelte";
  import DocumentRows from "./DocumentRows.svelte";

  interface Props {
    oncreate: (kind: DocKind) => void;
    onopen: (id: string) => void;
    onnavigate: (target: HomeTarget) => void;
    /** Open the list with the invoices still to be paid, or those past their date. */
    onmoney?: (show: "pending" | "overdue") => void;
  }

  let { oncreate, onopen, onnavigate, onmoney }: Props = $props();
  const f = es.facturas;
  const RECENT = 6;
  const places: { to: HomeTarget; name: "allDocuments" | "clients" | "catalogue" | "templates"; icon: IconName }[] = [
    { to: "documents", name: "allDocuments", icon: "documents" },
    { to: "clients", name: "clients", icon: "clients" },
    { to: "catalogue", name: "catalogue", icon: "prices" },
    { to: "templates", name: "templates", icon: "template" },
  ];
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

  <div class="create">
    <button type="button" class="btn btn-primary new" onclick={() => oncreate("factura")}>
      <Icon name="add" size={1.375} stroke={2.75} />{f.newInvoice}
    </button>
    <button type="button" class="btn" aria-label={f.newQuote} onclick={() => oncreate("presupuesto")}>
      <Icon name="quote" />{isNarrow() ? f.kinds.presupuesto : f.newQuote}
    </button>
    <button type="button" class="btn" aria-label={f.newDeliveryNote} onclick={() => oncreate("albaran")}>
      <Icon name="note" />{isNarrow() ? f.kinds.albaran : f.newDeliveryNote}
    </button>
  </div>

  <div class="columns">
    <div class="money">
      {#if money && (money.pending_count > 0 || money.quarter_count > 0)}
        <section class="group" aria-label={f.money.title}>
          <button type="button" class="line" onclick={() => onmoney?.("pending")}>
            <Icon name="money" size={1.375} />
            <span class="name">{f.money.pending}<small>{plural(f.money.invoices, money.pending_count)}</small></span>
            <strong>{formatEuros(money.pending_cents)}</strong>
          </button>
          {#if money.overdue_count > 0}
            <button type="button" class="line overdue" onclick={() => onmoney?.("overdue")}>
              <Icon name="warn" size={1.375} />
              <span class="name">{f.money.overdue}<small>{plural(f.money.overdueInvoices, money.overdue_count)}</small></span>
              <strong>{formatEuros(money.overdue_cents)}</strong>
            </button>
          {/if}
        </section>
      {/if}
    </div>

    <div class="extra">
      {#if money && money.quarter_count > 0}
        <div class="group">
          <p class="line">
            <Icon name="invoice" size={1.375} />
            <span class="name">{f.money.quarter}<small>{f.money.noVat.replace("{iva}", formatEuros(money.quarter_iva_cents))}</small></span>
            <strong>{formatEuros(money.quarter_base_cents)}</strong>
          </p>
        </div>
      {/if}
      {#if notes > 0}
        <button type="button" class="group line notes" onclick={() => onnavigate("notes")}>
          <Icon name="note" size={1.375} />
          <span class="name">{plural(f.money.notes, notes)}</span>
          <Icon name="go" />
        </button>
      {/if}
      <TalonarioLine />
    </div>

    <section class="group recent" aria-labelledby="recent-title">
      <div class="head">
        <h3 id="recent-title">{f.recent}</h3>
        {#if recent.length > 0}
          <button type="button" class="link-button" aria-label={f.seeAllLabel} onclick={() => onnavigate("documents")}>
            {f.seeAll}
          </button>
        {/if}
      </div>
      <DocumentRows labelledby="recent-title" rows={recent} {onopen} empty={f.noDocuments} />
    </section>

    <ul class="group places">
      {#each places as place (place.to)}
        <li>
          <button type="button" class="line" onclick={() => onnavigate(place.to)}>
            <Icon name={place.icon} size={1.375} />
            <span class="name">{f[place.name]}</span>
            <Icon name="go" />
          </button>
        </li>
      {/each}
    </ul>
  </div>
</section>

<style>
  .create {
    display: grid;
    grid-template-columns: 1.6fr 1fr 1fr;
    gap: 0.75rem;
    margin-bottom: var(--space-4);
  }
  .create .btn {
    min-height: 4rem;
    border-radius: 1.125rem;
    font-size: 1.125rem;
  }
  .create .btn:not(.new) {
    background: var(--bg);
  }
  .create .btn:not(.new):hover {
    background: var(--surface-3);
  }
  .create .new {
    font-size: 1.375rem;
    font-weight: 700;
  }

  /* Computer: the documents at the left; money and places at the right. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 24rem);
    grid-template-rows: auto auto 1fr;
    grid-template-areas: "recent money" "recent extra" "recent places";
    align-items: start;
    gap: var(--space-3);
  }
  .money {
    grid-area: money;
  }
  .extra {
    grid-area: extra;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-3);
  }
  .recent {
    grid-area: recent;
  }
  .places {
    grid-area: places;
  }
  /* Nothing to say there: no empty gap. */
  .money:empty,
  .extra:empty {
    display: none;
  }
  .group {
    margin: 0;
    padding: 0.375rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--bg);
    list-style: none;
  }
  .line {
    display: flex;
    /* With very large text the amount goes below, instead of cutting the words. */
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.875rem;
    width: 100%;
    max-width: none;
    min-height: 3.625rem;
    margin: 0;
    padding: var(--space-2) 0.75rem;
    border: 0;
    border-radius: var(--radius);
    background: none;
    line-height: 1.3;
    text-align: start;
  }
  button.line {
    cursor: pointer;
  }
  button.line:hover {
    background: var(--surface-2);
  }
  button.line:focus-visible {
    outline-offset: -3px;
  }
  .line > :global(svg) {
    flex: none;
    color: var(--primary-text);
  }
  .line > .name ~ :global(svg) {
    color: var(--text-muted);
  }
  .name {
    flex: 1 1 6rem;
    min-width: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--text-muted);
    font-size: 0.9375rem;
    font-weight: 400;
  }
  .line strong {
    margin-inline-start: auto;
    font-size: 1.1875rem;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .overdue,
  .overdue small,
  .overdue > :global(svg) {
    color: var(--warn);
  }
  button.notes {
    padding: 0.875rem 1.125rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--surface-2);
    color: var(--primary-text);
  }
  button.notes:hover {
    background: var(--surface-3);
  }
  .head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--space-2);
    padding: var(--space-1) 0.75rem 0;
  }
  .head h3 {
    margin: 0;
  }
  .recent :global(.muted) {
    padding: 0 0.75rem;
  }

  @media (max-width: 60rem) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: none;
      grid-template-areas: "money" "recent" "extra" "places";
    }
    .create {
      grid-template-columns: 1fr 1fr;
    }
    .create .new {
      grid-column: 1 / -1;
      min-height: 4.25rem;
    }
  }
  @media (max-width: 40rem) {
    /* Two columns while they fit (one with very large text). */
    .create {
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
    }
    .create .btn:not(.new) {
      padding-inline: var(--space-2);
      font-size: 1.0625rem;
    }
  }
</style>
