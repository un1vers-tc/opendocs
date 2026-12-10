<!--
  Data table with a caption and real header cells (scope="col"; the first
  column can be the row header). On narrow screens it scrolls inside its own
  focusable region instead of the whole page (WCAG 1.4.10).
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
  }

  let {
    caption,
    hideCaption = false,
    columns,
    rows,
    rowHeader = true,
    cell,
    empty = es.ui.emptyTable,
  }: Props = $props();

  const uid = $props.id();
</script>

{#if rows.length === 0}
  <p class="muted">{empty}</p>
{:else}
  <!-- A scrollable region must be focusable so it can be scrolled with the keyboard. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="scroll" role="region" aria-labelledby="{uid}-caption" tabindex="0">
    <table>
      <caption id="{uid}-caption" class:sr-only={hideCaption}>{caption}</caption>
      <thead>
        <tr>
          {#each columns as column (column.key)}
            <th scope="col" class:num={column.numeric}>{column.label}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.id)}
          <tr>
            {#each columns as column, i (column.key)}
              {#if i === 0 && rowHeader}
                <th scope="row" class:num={column.numeric}>{@render cell(row, column)}</th>
              {:else}
                <td class:num={column.numeric}>{@render cell(row, column)}</td>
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
    overflow-x: auto;
    max-width: 100%;
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  caption {
    text-align: left;
    font-weight: 600;
    padding-bottom: var(--space-2);
  }
  th,
  td {
    text-align: left;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border);
    vertical-align: middle;
  }
  thead th {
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
</style>
