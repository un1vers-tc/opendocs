<!-- Table of documents; the first cell of each row opens the document. -->
<script lang="ts">
  import type { DocumentSummary } from "../../lib/api/types";
  import { displayDate, todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { documentName, documentState, isOverdue, stateIcon } from "./labels";

  interface Props {
    caption: string;
    rows: DocumentSummary[];
    onopen: (id: string) => void;
    empty?: string;
    /** The caption repeats a visible heading: keep it for screen readers only. */
    hideCaption?: boolean;
  }

  let { caption, rows, onopen, empty, hideCaption = false }: Props = $props();
  const c = es.facturas.columns;
  const today = todayIso();
  const columns: Column[] = [
    { key: "number", label: c.number },
    { key: "date", label: c.date },
    { key: "client", label: c.client },
    { key: "total", label: c.total, numeric: true },
    { key: "state", label: c.state },
  ];
</script>

<Table {caption} {hideCaption} {columns} {rows} {empty}>
  {#snippet cell(doc, column)}
    {#if column.key === "number"}
      <button type="button" class="link-button" onclick={() => onopen(doc.id)}>
        {documentName(doc)}
      </button>
    {:else if column.key === "date"}
      {displayDate(doc.issue_date)}
    {:else if column.key === "client"}
      {doc.client_name || es.facturas.noClient}
    {:else if column.key === "total"}
      {formatEuros(doc.total_cents)}
    {:else}
      {#if stateIcon(doc, today)}<span
          class:overdue={isOverdue(doc, today)}
          class="icon"
          aria-hidden="true">{stateIcon(doc, today)}</span
        >{/if}
      {documentState(doc, today)}
    {/if}
  {/snippet}
</Table>


<style>
  .icon {
    margin-inline-end: 0.25em;
  }
  .overdue {
    font-weight: 700;
    color: var(--warn);
  }
</style>
