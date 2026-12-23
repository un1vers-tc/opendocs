<!-- Documents in a list like the movements of a bank: the whole row opens the document. -->
<script lang="ts">
  import type { DocumentSummary } from "../../lib/api/types";
  import { displayDate, todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import KindMark from "./KindMark.svelte";
  import { documentName, documentState, shortState, stateLook } from "./labels";

  interface Props {
    /** Id of the heading that names the list. */
    labelledby?: string;
    label?: string;
    rows: DocumentSummary[];
    onopen: (id: string) => void;
    empty?: string;
    /** With the date and the whole state. */
    full?: boolean;
  }

  let { labelledby, label, rows, onopen, empty = es.ui.emptyTable, full = false }: Props = $props();
  const today = todayIso();
</script>

{#if rows.length === 0}
  <p class="muted">{empty}</p>
{:else}
  <ul aria-labelledby={labelledby} aria-label={label}>
    {#each rows as doc (doc.id)}
      <li>
        <button type="button" onclick={() => onopen(doc.id)}>
          <KindMark kind={doc.kind} />
          <span class="who">
            <!-- A number is never cut at its hyphens. -->
            <strong>{#each documentName(doc).split(" ") as word, i (i)}{i ? " " : ""}<span class="word">{word}</span>{/each}</strong>
            <span class="sub">{doc.client_name || es.facturas.noClient}</span>
            {#if full}<span class="sub">{displayDate(doc.issue_date)}</span>{/if}
          </span>
          <span class="much">
            <strong>{formatEuros(doc.total_cents)}</strong>
            <span class="sub {stateLook(doc, today).tone}">{full ? documentState(doc, today) : shortState(doc, today)}</span>
          </span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  button {
    display: flex;
    /* With very large text the amount goes below, instead of cutting the words. */
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.75rem;
    width: 100%;
    min-height: 4rem;
    padding: 0.625rem var(--space-2);
    border: 0;
    border-radius: var(--radius);
    background: none;
    line-height: 1.3;
    text-align: start;
    cursor: pointer;
  }
  button:hover {
    background: var(--surface-2);
  }
  button:focus-visible {
    outline-offset: -3px;
  }
  .who,
  .much {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .who {
    flex: 1 1 6rem;
  }
  .much {
    flex: 0 1 auto;
    margin-inline-start: auto;
    text-align: end;
  }
  strong {
    font-size: 1.0625rem;
    font-weight: 700;
  }
  .much strong {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .word {
    white-space: nowrap;
  }
  .sub {
    color: var(--text-muted);
    font-size: 0.9375rem;
  }
  .sub.wait,
  .sub.late {
    color: var(--warn);
    font-weight: 600;
  }
  .sub.late {
    font-weight: 800;
  }
  .sub.paid {
    color: var(--ok);
    font-weight: 600;
  }
</style>
