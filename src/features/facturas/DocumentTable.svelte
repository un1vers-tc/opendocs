<!-- Table of documents; the first cell of each row opens the document. -->
<script lang="ts">
  import type { DocumentSummary } from "../../lib/api/types";
  import { displayDate } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { documentName, documentState } from "./labels";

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
      <button type="button" class="open" onclick={() => onopen(doc.id)}>
        {documentName(doc)}
      </button>
    {:else if column.key === "date"}
      {displayDate(doc.issue_date)}
    {:else if column.key === "client"}
      {doc.client_name || es.facturas.noClient}
    {:else if column.key === "total"}
      {formatEuros(doc.total_cents)}
    {:else}
      {documentState(doc)}
    {/if}
  {/snippet}
</Table>

<style>
  .open {
    min-height: var(--target);
    padding: var(--space-1) 0;
    border: none;
    background: none;
    color: var(--primary-text);
    font-weight: 600;
    text-align: left;
    text-decoration: underline;
    text-underline-offset: 0.15em;
    cursor: pointer;
  }
</style>
