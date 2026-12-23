<!-- Every document, with filters by kind, state and payment, and a warning for unpaid overdue invoices. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { listDocuments } from "../../lib/api/facturas";
  import type { DocKind, DocStatus, DocumentSummary, PaymentStatus } from "../../lib/api/types";
  import { todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import DocumentTable from "./DocumentTable.svelte";
  import OpenDocumentFile from "./OpenDocumentFile.svelte";
  import QuarterReport from "./QuarterReport.svelte";
  import { isOverdue } from "./labels";

  interface Props {
    onopen: (id: string) => void;
    /** From the home screen: only what is still to be paid, or past its date. */
    show?: "pending" | "overdue";
  }

  let { onopen, show }: Props = $props();
  const f = es.facturas;
  const t = f.filters;
  const KINDS: DocKind[] = ["factura", "rectificativa", "presupuesto", "albaran"];

  let kind = $state<DocKind | "">("");
  let status = $state<DocStatus | "">("");
  // "vencidas" asks for pending invoices and keeps those past their due date.
  let payment = $state<PaymentStatus | "vencidas" | "">(
    untrack(() => (show === "overdue" ? "vencidas" : show === "pending" ? "pendiente" : "")),
  );
  let includeArchived = $state(false);
  let rows = $state<DocumentSummary[]>([]);
  let loaded = $state(false);
  /** Bumped when a document file was imported, so the list reloads. */
  let imported = $state(0);
  /** Only the newest request may fill the table (a slow one could arrive last). */
  let request = 0;

  $effect(() => {
    void imported;
    const filter = {
      kind: kind || null,
      status: status || null,
      payment: payment === "vencidas" ? "pendiente" : payment || null,
      include_archived: includeArchived,
    };
    const mine = ++request;
    listDocuments(filter)
      .then((list) => {
        if (mine !== request) return;
        rows = list;
        loaded = true;
      })
      .catch((error: unknown) => announce(errorMessage(error), "error"));
  });

  const today = todayIso();
  const shown = $derived(payment === "vencidas" ? rows.filter((doc) => isOverdue(doc, today)) : rows);
  const overdue = $derived(shown.filter((doc) => isOverdue(doc, today)).length);
  const count = $derived(shown.length === 1 ? t.one : t.count.replace("{n}", String(shown.length)));
</script>

<h2 tabindex="-1">{f.allDocuments}</h2>

<fieldset class="filters">
  <legend>{t.title}</legend>
  <label>
    {t.kind}
    <select class="control" bind:value={kind}>
      <option value="">{t.allKinds}</option>
      {#each KINDS as k (k)}<option value={k}>{t.kindsPlural[k]}</option>{/each}
    </select>
  </label>
  <label>
    {t.status}
    <select class="control" bind:value={status}>
      <option value="">{t.allStatus}</option>
      <option value="borrador">{t.drafts}</option>
      <option value="emitida">{t.issued}</option>
    </select>
  </label>
  <label>
    {t.payment}
    <select class="control" bind:value={payment}>
      <option value="">{t.allPayments}</option>
      <option value="pendiente">{t.pending}</option>
      <option value="vencidas">{t.overdueOnly}</option>
      <option value="pagada">{t.paid}</option>
    </select>
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={includeArchived} />
    {t.archived}
  </label>
</fieldset>

{#if overdue > 0}
  <p class="note-warn">
    <Icon name="warn" />
    <strong>{overdue === 1 ? t.overdueOne : t.overdue.replace("{n}", String(overdue))}</strong>
  </p>
{/if}

<p class="muted" role="status">{loaded ? count : ""}</p>

<DocumentTable caption={f.allDocuments} hideCaption rows={shown} {onopen} empty={t.none} />

<OpenDocumentFile {onopen} onimported={() => imported++} />

<QuarterReport />

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
    margin: 0 0 var(--space-3);
  }
  .filters label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-weight: 600;
  }
  .control {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .filters .check {
    flex-direction: row;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    cursor: pointer;
  }
  .check input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--primary);
  }
  /* Phone: two filters in a row, so that the documents are on the first screen. */
  @media (max-width: 40rem) {
    .filters {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 8.5rem), 1fr));
    }
    .filters legend,
    .filters .check {
      grid-column: 1 / -1;
    }
    .filters select {
      width: 100%;
    }
  }
</style>
