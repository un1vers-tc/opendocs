<!--
  Client details. Only the name is required to save; an invoice also needs
  the NIF and the address (checked when it is issued). Spanish NIFs are
  checked here and again in the core.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { fieldMessage, toApiError, errorMessage } from "../../lib/api/errors";
  import { saveClient } from "../../lib/api/facturas";
  import type { Client, ClientInput } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { validateTaxId } from "../../lib/validate";

  interface Props {
    /** Form id, so the dialog's "Guardar" button can submit it. */
    formId: string;
    id: string | null;
    initial: ClientInput;
    onsaved: (client: Client) => void;
    busy?: boolean;
  }

  let { formId, id, initial, onsaved, busy = $bindable(false) }: Props = $props();
  const t = es.facturas.clientsScreen;
  const w = es.facturas.wizard;
  const ORDER = ["name", "nif", "email", "country"] as const;

  // A copy of the client's data only (the parent remounts the form for another client).
  let client = $state<ClientInput>(
    untrack(() => {
      const { name, nif, address, postal_code, city, province, country, email, phone, notes } =
        initial;
      return { name, nif, address, postal_code, city, province, country, email, phone, notes };
    }),
  );
  let errors = $state<Record<string, string>>({});
  let form: HTMLFormElement | undefined = $state();

  function check(): Record<string, string> {
    const found: Record<string, string> = {};
    if (!client.name.trim()) found.name = fieldMessage("name", "required");
    const spanish = !client.country.trim() || client.country.trim().toUpperCase() === "ES";
    if (client.nif.trim() && spanish) {
      const nif = validateTaxId(client.nif);
      if (!nif.ok) found.nif = fieldMessage("nif", nif.error);
    }
    return found;
  }

  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const first = ORDER.find((field) => found[field]);
    if (!first) return false;
    await tick();
    form?.querySelector<HTMLElement>(`[name="${first}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || (await report(check()))) return;
    busy = true;
    try {
      const saved = await saveClient(id, $state.snapshot(client));
      announce(t.saved, "ok");
      onsaved(saved);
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
</script>

<form id={formId} bind:this={form} onsubmit={submit} novalidate>
  <Field
    label={t.name}
    name="name"
    autocomplete="off"
    required
    bind:value={client.name}
    error={errors.name}
  />
  <Field
    label={w.nif}
    name="nif"
    hint={t.nifHint}
    autocapitalize="characters"
    spellcheck={false}
    bind:value={client.nif}
    error={errors.nif}
  />
  <Field label={w.address} name="address" autocomplete="off" bind:value={client.address} />
  <div class="row">
    <Field
      label={w.postalCode}
      name="postal_code"
      inputmode="numeric"
      autocomplete="off"
      bind:value={client.postal_code}
    />
    <Field label={w.city} name="city" autocomplete="off" bind:value={client.city} />
  </div>
  <div class="row">
    <Field label={w.province} name="province" autocomplete="off" bind:value={client.province} />
    <Field
      label={t.country}
      name="country"
      hint={t.countryHint}
      maxlength={2}
      autocapitalize="characters"
      autocomplete="off"
      bind:value={client.country}
    />
  </div>
  <div class="row">
    <Field label={w.phone} name="phone" type="tel" autocomplete="off" bind:value={client.phone} />
    <Field
      label={w.email}
      name="email"
      type="email"
      autocomplete="off"
      bind:value={client.email}
      error={errors.email}
    />
  </div>
  <Field label={t.notes} multiline bind:value={client.notes} />
</form>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-3);
  }
  .row > :global(*) {
    flex: 1 1 12rem;
  }
</style>
