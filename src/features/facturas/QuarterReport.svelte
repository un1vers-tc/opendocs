<!-- «Informe trimestral»: saves an Excel file with the issued invoices of a quarter for the gestor. -->
<script lang="ts" module>
  export type Quarter = 1 | 2 | 3 | 4;

  /**
   * Quarter proposed on `today` (`YYYY-MM-DD`): during the first month of a
   * quarter, the one that just ended (the gestor asks for it then);
   * otherwise the current one.
   */
  export function defaultQuarter(today: string): { year: number; quarter: Quarter } {
    const year = Number(today.slice(0, 4));
    const month = Number(today.slice(5, 7));
    const current = Math.ceil(month / 3) as Quarter;
    if ((month - 1) % 3 !== 0) return { year, quarter: current };
    return current === 1 ? { year: year - 1, quarter: 4 } : { year, quarter: (current - 1) as Quarter };
  }
</script>

<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import { exportQuarter } from "../../lib/api/files";
  import { savedMessage } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import { todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.facturas.report;
  const QUARTERS: Quarter[] = [1, 2, 3, 4];
  const uid = $props.id();
  const today = todayIso();
  const thisYear = Number(today.slice(0, 4));
  /** This year and the six before (invoices are kept at least that long). */
  const YEARS = Array.from({ length: 7 }, (_, i) => thisYear - i);
  const proposed = defaultQuarter(today);

  let year = $state(proposed.year);
  let quarter = $state<Quarter>(proposed.quarter);
  let busy = $state(false);
  let saved = $state("");
  const phone = isPhone();

  async function run(action: () => Promise<void>): Promise<void> {
    busy = true;
    try {
      await action();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      saved = await exportQuarter(year, quarter);
      announce(savedMessage(t.saved, saved, phone), "ok");
    });
</script>

<section class="report" aria-labelledby="{uid}-title">
  <h3 id="{uid}-title">{t.title}</h3>
  <p class="muted" id="{uid}-help">{t.help}</p>
  <div class="row">
    <label class="year">
      {t.year}
      <select class="control" bind:value={year} aria-describedby="{uid}-help">
        {#each YEARS as y (y)}<option value={y}>{y}</option>{/each}
      </select>
    </label>
    <fieldset class="quarters">
      <legend>{t.quarter}</legend>
      {#each QUARTERS as q (q)}
        <label class="choice">
          <input type="radio" name="{uid}-quarter" value={q} bind:group={quarter} />
          {t.quarters[q]}
        </label>
      {/each}
    </fieldset>
  </div>
  <div class="actions">
    <Button variant="primary" {busy} onclick={save}>{t.save}</Button>
  </div>
  {#if saved}<SavedFile path={saved} {phone} />{/if}
</section>

<style>
  .report {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3) var(--space-4);
    margin: var(--space-4) 0 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }
  .year {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-weight: 600;
  }
  .control {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .quarters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
    border: 0;
    padding: 0;
    margin: 0;
  }
  legend {
    font-weight: 600;
    padding: 0;
    margin-bottom: var(--space-1);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    padding: 0 var(--space-2);
    cursor: pointer;
  }
  .choice input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--primary);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
