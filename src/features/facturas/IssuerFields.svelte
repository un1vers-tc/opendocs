<!--
  The contractor's own details as one fieldset (first-run wizard and Ajustes).
-->
<script lang="ts">
  import type { Issuer } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Field from "../../lib/ui/Field.svelte";
  import LogoPicker from "./LogoPicker.svelte";

  let {
    issuer = $bindable(),
    errors,
    legend = es.facturas.wizard.yourData,
  }: { issuer: Issuer; errors: Record<string, string>; legend?: string } = $props();
  const t = es.facturas.wizard;
</script>

<fieldset>
  <legend>{legend}</legend>
  <Field
    label={t.legalName}
    name="legal_name"
    autocomplete="organization"
    required
    bind:value={issuer.legal_name}
    error={errors.legal_name}
  />
  <Field
    label={t.nif}
    name="nif"
    hint={t.nifHint}
    autocapitalize="characters"
    spellcheck={false}
    required
    bind:value={issuer.nif}
    error={errors.nif}
  />
  <Field
    label={t.address}
    name="address"
    autocomplete="street-address"
    required
    bind:value={issuer.address}
    error={errors.address}
  />
  <div class="row">
    <Field
      label={t.postalCode}
      name="postal_code"
      autocomplete="postal-code"
      inputmode="numeric"
      required
      bind:value={issuer.postal_code}
      error={errors.postal_code}
    />
    <Field
      label={t.city}
      name="city"
      autocomplete="address-level2"
      required
      bind:value={issuer.city}
      error={errors.city}
    />
  </div>
  <Field label={t.province} name="province" autocomplete="address-level1" bind:value={issuer.province} />
  <div class="row">
    <Field label={t.phone} name="phone" type="tel" autocomplete="tel" bind:value={issuer.phone} />
    <Field
      label={t.email}
      name="email"
      type="email"
      autocomplete="email"
      bind:value={issuer.email}
      error={errors.email}
    />
  </div>
  <Field
    label={t.iban}
    name="iban"
    hint={t.ibanHint}
    autocapitalize="characters"
    spellcheck={false}
    bind:value={issuer.iban}
    error={errors.iban}
  />
  <LogoPicker bind:hash={issuer.logo_blob} />
</fieldset>

<style>
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3) var(--space-4);
    margin: 0 0 var(--space-4);
  }
  legend {
    font-weight: 700;
    font-size: 1.25rem;
    padding: 0 var(--space-2);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-3);
  }
  .row > :global(*) {
    flex: 1 1 14rem;
  }
</style>
