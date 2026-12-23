<!--
  Data table with a caption and real header cells (scope="col"; the first
  column can be the row header). When there is little room (a phone, or large
  text) each row becomes a card with the column name before each value; the
  explicit table roles keep it a table for screen readers, which otherwise drop
  the semantics once the cells are no longer laid out as a table. If even that
  does not fit, it scrolls inside its own focusable region (WCAG 1.4.10).
-->
<script lang="ts" module>
  export interface Column {
    key: string;
    label: string;
    /** Right-aligned with tabular digits (amounts). */
    numeric?: boolean;
  }
</script>

<script lang="ts" generics="T extends { id: string }">
  import type { Snippet } from "svelte";
  import { es } from "../i18n/es";

  interface Props {
    caption: string;
    /** Hide the caption visually (it stays for screen readers). */
    hideCaption?: boolean;
    columns: Column[];
    rows: T[];
    /** The first column names the row (scope="row"). */
    rowHeader?: boolean;
    cell: Snippet<[T, Column]>;
    empty?: string;
    /** Already on a sheet: without its own. */
    plain?: boolean;
  }

  let {
    caption,
    hideCaption = false,
    columns,
    rows,
    rowHeader = true,
    cell,
    empty = es.ui.emptyTable,
    plain = false,
  }: Props = $props();

  const uid = $props.id();
</script>

{#if rows.length === 0}
  <p class="muted">{empty}</p>
{:else}
  <!-- A scrollable region must be focusable so it can be scrolled with the keyboard. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="scroll" class:plain role="region" aria-labelledby="{uid}-caption" tabindex="0">
    <!-- svelte-ignore a11y_no_redundant_roles -->
    <table role="table">
      <caption id="{uid}-caption" class:sr-only={hideCaption}>{caption}</caption>
      <!-- svelte-ignore a11y_no_redundant_roles -->
      <thead role="rowgroup">
        <!-- svelte-ignore a11y_no_redundant_roles -->
        <tr role="row">
          {#each columns as column (column.key)}
            <!-- svelte-ignore a11y_no_redundant_roles -->
            <th scope="col" role="columnheader" class:num={column.numeric}>{column.label}</th>
          {/each}
        </tr>
      </thead>
      <!-- svelte-ignore a11y_no_redundant_roles -->
      <tbody role="rowgroup">
        {#each rows as row (row.id)}
          <!-- svelte-ignore a11y_no_redundant_roles -->
          <tr role="row">
            {#each columns as column, i (column.key)}
              {#if i === 0 && rowHeader}
                <th scope="row" role="rowheader" class:num={column.numeric}>
                  {@render cell(row, column)}
                </th>
              {:else}
                <!-- svelte-ignore a11y_no_redundant_roles -->
                <td role="cell" class:num={column.numeric}>
                  {#if column.label}<span class="label" aria-hidden="true">{column.label}:</span>{/if}
                  {@render cell(row, column)}
                </td>
              {/if}
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .scroll {
    border: 1px solid var(--line);
    border-radius: var(--radius-sheet);
    background: var(--bg);
    overflow-x: auto;
    max-width: 100%;
    container-type: inline-size;
  }
  .plain {
    border-width: 0;
    border-radius: 0;
  }
  .plain :is(th, td):first-child {
    padding-inline-start: 0;
  }
  .plain :is(th, td):last-child {
    padding-inline-end: 0;
  }
  .label {
    display: none;
  }

  table {
    border-collapse: collapse;
    width: 100%;
  }
  caption {
    text-align: left;
    font-weight: 700;
    padding: var(--space-3) var(--space-3) var(--space-1);
  }
  th,
  td {
    text-align: left;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--line);
    vertical-align: middle;
  }
  thead th {
    border-bottom-color: var(--border);
    color: var(--text-muted);
    font-size: 1rem;
    font-weight: 600;
  }
  tbody tr:last-child > * {
    border-bottom: 0;
  }
  tbody tr:hover {
    background: var(--surface);
  }
  tbody th {
    font-weight: 600;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  @container (max-width: 36rem) {
    table,
    tbody,
    tr,
    th,
    td {
      display: block;
    }
    thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
    tbody tr {
      border-bottom: 1px solid var(--line);
      padding-block: var(--space-2);
    }
    tbody tr:last-child {
      border-bottom: 0;
    }
    tbody th,
    tbody td {
      border-bottom: 0;
      padding-block: var(--space-1);
    }
    tbody th {
      font-size: 1.125rem;
    }
    .num {
      text-align: left;
      white-space: normal;
    }
    .label {
      display: inline;
      font-weight: 600;
      margin-inline-end: var(--space-2);
    }
  }
</style>
