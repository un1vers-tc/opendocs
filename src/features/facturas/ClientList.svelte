<!-- Clients: search, add, edit and delete. Editing happens in a dialog. -->
<script lang="ts">
  import { focusLater } from "../../lib/ui/focusLater";
  import { onMount } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { deleteClient, eraseClient, listClients } from "../../lib/api/facturas";
  import type { Client, ClientInput } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { matchesQuery } from "../../lib/text";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import ClientForm from "./ClientForm.svelte";

  /** Focus targets when a delete asks for confirmation (WCAG 2.4.3). */
  const KEEP = '[data-confirm="no"]';

  const t = es.facturas.clientsScreen;
  const FORM_ID = "client-form";
  const EMPTY: ClientInput = {
    name: "",
    nif: "",
    address: "",
    postal_code: "",
    city: "",
    province: "",
    country: "ES",
    email: "",
    phone: "",
    notes: "",
  };
  const columns: Column[] = [
    { key: "name", label: t.columns.name },
    { key: "nif", label: t.columns.nif },
    { key: "city", label: t.columns.city },
    { key: "phone", label: t.columns.phone },
  ];

  let clients = $state<Client[]>([]);
  let query = $state("");
  let open = $state(false);
  let editing = $state<{ id: string | null; input: ClientInput } | null>(null);
  let confirming = $state<"remove" | "erase" | null>(null);
  let busy = $state(false);

  const visible = $derived(
    query.trim() ? clients.filter((c) => matchesQuery(`${c.name} ${c.nif}`, query)) : clients,
  );

  async function load(): Promise<void> {
    try {
      clients = await listClients();
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }
  onMount(load);

  function edit(client: Client | null): void {
    confirming = null;
    editing = client
      ? { id: client.id, input: { ...EMPTY, ...client } }
      : { id: null, input: { ...EMPTY } };
    open = true;
  }

  async function saved(): Promise<void> {
    open = false;
    await load();
  }

  async function erase(): Promise<void> {
    if (!editing?.id) return;
    busy = true;
    try {
      const report = await eraseClient(editing.id);
      const n = report.invoices_kept;
      announce(
        n === 0 ? t.erased : n === 1 ? t.erasedKeptOne : t.erasedKept.replace("{n}", String(n)),
        "ok",
      );
      open = false;
      await load();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  async function remove(): Promise<void> {
    if (!editing?.id) return;
    busy = true;
    try {
      await deleteClient(editing.id);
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

<h2 tabindex="-1">{es.facturas.clients}</h2>

<p>
  <Button variant="primary" onclick={() => edit(null)}>
    <span aria-hidden="true">➕</span>
    {t.add}
  </Button>
</p>

<Field label={t.search} hint={t.searchHint} type="search" autocomplete="off" bind:value={query} />

<Table
  caption={es.facturas.clients}
  hideCaption
  {columns}
  rows={visible}
  empty={clients.length ? t.noMatch : t.empty}
>
  {#snippet cell(client, column)}
    {#if column.key === "name"}
      <button type="button" class="link-button" onclick={() => edit(client)}>{client.name}</button>
    {:else if column.key === "nif"}
      {client.nif}
    {:else if column.key === "city"}
      {client.city}
    {:else}
      {client.phone}
    {/if}
  {/snippet}
</Table>

<Dialog bind:open title={editing?.id ? t.edit : t.add} onclose={() => (editing = null)}>
  {#if editing}
    {#key editing}
      <ClientForm formId={FORM_ID} id={editing.id} initial={editing.input} onsaved={saved} bind:busy />
    {/key}
    {#if confirming}
      <p class="confirm" role="alert">
        {confirming === "erase" ? t.eraseWarning : t.confirmRemove}
      </p>
    {/if}
  {/if}
  {#snippet actions()}
    {#if editing?.id && confirming}
      <Button variant="danger" {busy} onclick={confirming === "erase" ? erase : remove}>
        {confirming === "erase" ? t.eraseYes : t.confirmYes}
      </Button>
      <Button
        data-confirm="no"
        onclick={() => {
          const was = confirming;
          confirming = null;
          void focusLater(`[data-confirm="${was}"]`);
        }}>{t.confirmNo}</Button
      >
    {:else}
      {#if editing?.id}
        <Button
          variant="danger"
          data-confirm="remove"
          onclick={() => ((confirming = "remove"), void focusLater(KEEP))}>{t.remove}</Button
        >
        <Button
          variant="danger"
          data-confirm="erase"
          onclick={() => ((confirming = "erase"), void focusLater(KEEP))}>{t.erase}</Button
        >
      {/if}
      <Button type="submit" form={FORM_ID} variant="primary" {busy}>{t.save}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .confirm {
    font-weight: 600;
    color: var(--danger);
  }
</style>
