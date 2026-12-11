<!--
  Catalogue of usual jobs (description, unit, price) to fill invoice lines
  quickly. Prices are typed Spanish style ("15,50") and stored in cents.
-->
<script lang="ts">
  import { focusLater } from "../../lib/ui/focusLater";
  import { onMount, tick } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { deleteCatalogueItem, listCatalogue, saveCatalogueItem } from "../../lib/api/facturas";
  import type { CatalogueItem, Unit } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { formatCents, formatEuros } from "../../lib/money";
  import { parseCents } from "../../lib/numbers";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  /** Focus targets when a delete asks for confirmation (WCAG 2.4.3). */
  const KEEP = '[data-confirm="no"]';
  const START = '[data-confirm="start"]';

  const f = es.facturas;
  const t = f.catalogueScreen;
  const UNITS: Unit[] = ["m2", "ml", "h", "ud"];
  const columns: Column[] = [
    { key: "description", label: t.columns.description },
    { key: "unit", label: t.columns.unit },
    { key: "price", label: t.columns.price, numeric: true },
  ];

  interface Draft {
    id: string | null;
    description: string;
    unit: Unit;
    price: string;
    active: boolean;
  }

  let items = $state<CatalogueItem[]>([]);
  let open = $state(false);
  let draft = $state<Draft | null>(null);
  let errors = $state<Record<string, string>>({});
  let confirming = $state(false);
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  async function load(): Promise<void> {
    try {
      items = await listCatalogue();
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }
  onMount(load);

  function edit(item: CatalogueItem | null): void {
    errors = {};
    confirming = false;
    draft = item
      ? {
          id: item.id,
          description: item.description,
          unit: item.unit,
          price: formatCents(item.unit_price_cents),
          active: item.active,
        }
      : { id: null, description: "", unit: "m2", price: "", active: true };
    open = true;
  }

  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const first = (["description", "unit_price"] as const).find((field) => found[field]);
    if (!first) return false;
    await tick();
    form?.querySelector<HTMLElement>(`[name="${first}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!draft || busy) return;
    const found: Record<string, string> = {};
    if (!draft.description.trim()) found.description = fieldMessage("description", "required");
    const price = parseCents(draft.price);
    if (!price.ok) {
      found.unit_price = fieldMessage("unit_price", price.error === "empty" ? "required" : price.error);
    }
    if ((await report(found)) || !price.ok) return;
    busy = true;
    try {
      await saveCatalogueItem(draft.id, {
        description: draft.description,
        unit: draft.unit,
        unit_price_cents: price.value,
        active: draft.active,
      });
      announce(t.saved, "ok");
      open = false;
      await load();
    } catch (error) {
      const e = toApiError(error);
      if (e.code === "invalid" && e.field && e.reason) {
        await report({ [e.field]: fieldMessage(e.field, e.reason) });
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = false;
    }
  }

  async function remove(): Promise<void> {
    if (!draft?.id) return;
    busy = true;
    try {
      await deleteCatalogueItem(draft.id);
      announce(t.removed, "ok");
      open = false;
      await load();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<h2 tabindex="-1">{f.catalogue}</h2>
<p>{t.intro}</p>
<p>
  <Button variant="primary" onclick={() => edit(null)}>
    <span aria-hidden="true">➕</span>
    {t.add}
  </Button>
</p>

<Table caption={f.catalogue} hideCaption {columns} rows={items} empty={t.empty}>
  {#snippet cell(item, column)}
    {#if column.key === "description"}
      <button type="button" class="link-button" onclick={() => edit(item)}>
        {item.description}
      </button>
      {#if !item.active}<span class="muted"> ({t.hidden})</span>{/if}
    {:else if column.key === "unit"}
      {f.units[item.unit]}
    {:else}
      {formatEuros(item.unit_price_cents)}
    {/if}
  {/snippet}
</Table>

<Dialog bind:open title={draft?.id ? t.edit : t.add}>
  {#if draft}
    <form id="catalogue-form" bind:this={form} onsubmit={submit} novalidate>
      <Field
        label={t.description}
        name="description"
        hint={t.descriptionHint}
        autocomplete="off"
        required
        bind:value={draft.description}
        error={errors.description}
      />
      <Field label={t.unit}>
        {#snippet children(control)}
          <select
            id={control.id}
            class="control"
            aria-describedby={control.describedby}
            bind:value={draft!.unit}
          >
            {#each UNITS as unit (unit)}
              <option value={unit}>{f.unitNames[unit]}</option>
            {/each}
          </select>
        {/snippet}
      </Field>
      <Field
        label={t.price}
        name="unit_price"
        hint={t.priceHint}
        inputmode="decimal"
        autocomplete="off"
        required
        bind:value={draft.price}
        error={errors.unit_price}
      />
      <label class="check">
        <input type="checkbox" bind:checked={draft.active} />
        {t.active}
      </label>
    </form>
    {#if confirming}
      <p class="confirm" role="alert">{t.confirmRemove}</p>
    {/if}
  {/if}
  {#snippet actions()}
    {#if draft?.id && confirming}
      <Button variant="danger" {busy} onclick={remove}>{f.clientsScreen.confirmYes}</Button>
      <Button data-confirm="no" onclick={() => ((confirming = false), void focusLater(START))}>
        {f.clientsScreen.confirmNo}
      </Button>
    {:else}
      {#if draft?.id}
        <Button
          variant="danger"
          data-confirm="start"
          onclick={() => ((confirming = true), void focusLater(KEEP))}>{t.remove}</Button
        >
      {/if}
      <Button type="submit" form="catalogue-form" variant="primary" {busy}>{t.save}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    font-weight: 600;
    cursor: pointer;
  }
  .check input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--primary);
  }
  .confirm {
    font-weight: 600;
    color: var(--danger);
  }
</style>
