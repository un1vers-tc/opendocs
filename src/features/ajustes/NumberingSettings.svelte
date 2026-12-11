<!--
  Ajustes → "Numeración de facturas": continue a series already started
  outside opendocx this year, so no number is repeated (RD 1619/2012 art. 6.1.a).
  Only possible while nothing has been issued in that series this year.
-->
<script lang="ts">
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { seriesStarts, setSeriesStart } from "../../lib/api/facturas";
  import type { SeriesStart } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  const year = new Date().getFullYear();

  type Draft = { number: string; date: string; errors: { number?: string; date?: string } };

  let series = $state<SeriesStart[]>([]);
  let loaded = $state(false);
  const empty = (): Draft => ({ number: "", date: "", errors: {} });
  let drafts = $state<Record<SeriesStart["kind"], Draft>>({
    factura: empty(),
    rectificativa: empty(),
  });
  let busy = $state<string | null>(null);

  async function load(): Promise<void> {
    try {
      series = await seriesStarts(year);
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      loaded = true;
    }
  }
  void load();

  function kindName(kind: SeriesStart["kind"]): string {
    return t.numberingKinds[kind];
  }

  function next(s: SeriesStart): string {
    return t.numberingNext.replace("{tipo}", kindName(s.kind)).replace("{numero}", s.next);
  }

  function focus(form: HTMLFormElement, name: string): void {
    form.querySelector<HTMLElement>(`[name="${name}"]`)?.focus();
  }

  async function save(event: SubmitEvent, s: SeriesStart): Promise<void> {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const draft = drafts[s.kind];
    const number = Number(draft.number.trim());
    draft.errors = {};
    if (!/^\d{1,5}$/.test(draft.number.trim()) || number < 1) {
      draft.errors.number = fieldMessage("last_number", "format");
    }
    if (!draft.date) draft.errors.date = fieldMessage("last_issue_date", "required");
    if (draft.errors.number || draft.errors.date) {
      focus(form, draft.errors.number ? "last_number" : "last_issue_date");
      return;
    }
    busy = s.kind;
    try {
      const saved = await setSeriesStart(s.kind, number, draft.date);
      series = series.map((item) => (item.kind === saved.kind ? saved : item));
      drafts[s.kind] = empty();
      announce(
        t.numberingSaved.replace("{tipo}", kindName(saved.kind)).replace("{numero}", saved.next),
        "ok",
      );
    } catch (raw) {
      const e = toApiError(raw);
      if (e.code === "invalid" && e.reason && e.field === "last_number") {
        draft.errors.number = fieldMessage("last_number", e.reason);
        focus(form, "last_number");
      } else if (e.code === "invalid" && e.reason && e.field === "last_issue_date") {
        draft.errors.date = fieldMessage("last_issue_date", e.reason);
        focus(form, "last_issue_date");
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = null;
    }
  }
</script>

<div class="card">
  <h3>{t.numberingTitle}</h3>
  {#if loaded && series.length === 0}
    <p class="muted">{t.numberingNotHere}</p>
  {:else}
    <p class="muted">{t.numberingHelp}</p>
    {#each series as s (s.kind)}
      <p><strong>{next(s)}</strong></p>
      {#if s.can_set}
        <form onsubmit={(event) => void save(event, s)} novalidate>
          <fieldset>
            <legend>{t.numberingLegend.replace("{tipo}", kindName(s.kind))}</legend>
            <Field
              label={t.lastNumber}
              name="last_number"
              hint={t.lastNumberHint}
              inputmode="numeric"
              bind:value={drafts[s.kind].number}
              error={drafts[s.kind].errors.number}
            />
            <Field
              label={t.lastIssueDate}
              name="last_issue_date"
              type="date"
              bind:value={drafts[s.kind].date}
              error={drafts[s.kind].errors.date}
            />
            <Button type="submit" busy={busy === s.kind}>{t.numberingSave}</Button>
          </fieldset>
        </form>
      {:else}
        <p class="muted">{t.numberingLocked}</p>
      {/if}
    {/each}
  {/if}
</div>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius, 0.5rem);
    padding: var(--space-3);
    margin: 0 0 var(--space-3);
  }
  legend {
    font-weight: 700;
    padding: 0 var(--space-1);
  }
</style>
