<!-- Table of documents; the first cell of each row opens the document. -->
<script lang="ts">
  import type { DocumentSummary } from "../../lib/api/types";
  import { displayDate } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { isNarrow } from "../../lib/ui/narrow.svelte";
  import DocumentRows from "./DocumentRows.svelte";
  import KindMark from "./KindMark.svelte";
  import { documentName } from "./labels";
  import StateChip from "./StateChip.svelte";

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

{#if isNarrow()}
  <div class="sheet"><DocumentRows label={caption} {rows} {onopen} {empty} full /></div>
{:else}
<Table {caption} {hideCaption} {columns} {rows} {empty}>
  {#snippet cell(doc, column)}
    {#if column.key === "number"}
      <span class="name">
        <KindMark kind={doc.kind} />
        <button type="button" class="link-button" onclick={() => onopen(doc.id)}>
          {documentName(doc)}
        </button>
      </span>
    {:else if column.key === "date"}
      {displayDate(doc.issue_date)}
    {:else if column.key === "client"}
      {doc.client_name || es.facturas.noClient}
    {:else if column.key === "total"}
      {formatEuros(doc.total_cents)}
    {:else}
      <StateChip {doc} />
    {/if}
  {/snippet}
</Table>
{/if}


<style>
  .sheet {
    padding: var(--space-1) var(--space-2);
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 0.625rem;
    white-space: nowrap;
  }
</style>
