<!--
  Home of "Facturas y albaranes". "Nueva factura" comes first and is the
  largest button; the other actions follow, then the latest documents.
-->
<script lang="ts" module>
  export type HomeTarget = "clients" | "catalogue" | "documents" | "templates";
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { listDocuments } from "../../lib/api/facturas";
  import type { DocKind, DocumentSummary } from "../../lib/api/types";
  import { todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import TalonarioLine from "../sync/TalonarioLine.svelte";
  import DocumentTable from "./DocumentTable.svelte";
  import { isOverdue } from "./labels";

  interface Props {
    oncreate: (kind: DocKind) => void;
    onopen: (id: string) => void;
    onnavigate: (target: HomeTarget) => void;
    /** Open the list filtered to unpaid invoices past their due date. */
    onoverdue?: () => void;
  }

  let { oncreate, onopen, onnavigate, onoverdue }: Props = $props();
  const f = es.facturas;
  const RECENT = 5;
  let recent = $state<DocumentSummary[]>([]);
  let overdue = $state(0);

  onMount(async () => {
    try {
      recent = (await listDocuments()).slice(0, RECENT);
    } catch {
      recent = []; // Outside the installed app: nothing to list.
    }
    try {
      const pending = await listDocuments({ kind: "factura", status: "emitida", payment: "pendiente" });
      const today = todayIso();
      overdue = pending.filter((doc) => isOverdue(doc, today)).length;
    } catch {
      overdue = 0;
    }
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

  {#if overdue > 0}
    <p>
      <button type="button" class="btn overdue" onclick={() => onoverdue?.()}>
        <span aria-hidden="true">⚠</span>
        {overdue === 1 ? f.homeOverdueOne : f.homeOverdue.replace("{n}", String(overdue))}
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
  .overdue {
    min-height: 3.5rem;
    font-size: 1.125rem;
    font-weight: 700;
    color: var(--warn);
    border-color: var(--warn);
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
