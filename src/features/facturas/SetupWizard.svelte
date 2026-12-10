<!--
  First run: the contractor's own details (RD 1619/2012 art. 6: name, NIF and
  address of the issuer), the usual IRPF and this device's name. One page,
  checked as the user types nothing; errors appear when they press "Guardar".
-->
<script lang="ts">
  import { tick } from "svelte";
  import { completeSetup } from "../../lib/api/facturas";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import type { Issuer } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { validateIban, validateTaxId } from "../../lib/validate";

  let { ondone }: { ondone: () => void } = $props();
  const t = es.facturas.wizard;

  /** Usual IRPF rates in basis points (0 %, 1 %, 7 %, 15 %). */
  const IRPF_OPTIONS = [0, 100, 700, 1500] as const;
  /** Form order: the first field with an error gets the focus. */
  const ORDER = [
    "legal_name",
    "nif",
    "address",
    "postal_code",
    "city",
    "email",
    "iban",
    "device_name",
  ] as const;

  let issuer = $state<Issuer>({
    legal_name: "",
    nif: "",
    address: "",
    postal_code: "",
    city: "",
    province: "",
    phone: "",
    email: "",
    iban: "",
    logo_blob: null,
  });
  let irpf = $state(0);
  let deviceName = $state(t.deviceDefault);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  function check(): Record<string, string> {
    const found: Record<string, string> = {};
    for (const field of ["legal_name", "address", "postal_code", "city"] as const) {
      if (!issuer[field].trim()) found[field] = fieldMessage(field, "required");
    }
    const nif = validateTaxId(issuer.nif);
    if (!nif.ok) found.nif = fieldMessage("nif", nif.error === "empty" ? "required" : nif.error);
    if (issuer.iban.trim()) {
      const iban = validateIban(issuer.iban);
      if (!iban.ok) found.iban = fieldMessage("iban", iban.error);
    }
    if (!deviceName.trim()) found.device_name = fieldMessage("device_name", "required");
    return found;
  }

  /** Shows the errors, announces how many and moves the focus to the first one. */
  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const fields = ORDER.filter((field) => found[field]);
    if (fields.length === 0) return false;
    announce(fields.length === 1 ? t.fixOne : t.fixMany.replace("{n}", String(fields.length)), "error");
    await tick();
    form?.querySelector<HTMLElement>(`[name="${fields[0]}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || (await report(check()))) return;
    busy = true;
    try {
      await completeSetup($state.snapshot(issuer), irpf, deviceName.trim());
      announce(t.done, "ok");
      ondone();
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

<section class="wizard" aria-labelledby="wizard-title">
  <h2 id="wizard-title" tabindex="-1">{t.title}</h2>
  <p>{t.intro}</p>
  <p class="muted">{t.privacy}</p>

  <form bind:this={form} onsubmit={submit} novalidate>
    <fieldset>
      <legend>{t.yourData}</legend>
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
      <Field
        label={t.province}
        name="province"
        autocomplete="address-level1"
        bind:value={issuer.province}
      />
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
    </fieldset>

    <fieldset class="choices" aria-describedby="irpf-hint">
      <legend>{t.irpfLegend}</legend>
      <p id="irpf-hint" class="muted">{t.irpfHint}</p>
      {#each IRPF_OPTIONS as rate (rate)}
        <label class="choice">
          <input type="radio" name="irpf" value={rate} bind:group={irpf} />
          {rate / 100} %
        </label>
      {/each}
    </fieldset>

    <Field
      label={t.device}
      name="device_name"
      hint={t.deviceHint}
      required
      bind:value={deviceName}
      error={errors.device_name}
    />

    <Button type="submit" variant="primary" big {busy}>{t.save}</Button>
  </form>
</section>

<style>
  .wizard {
    max-width: 44rem;
  }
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
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .choices p {
    flex-basis: 100%;
    margin: 0;
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    min-width: 6rem;
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    cursor: pointer;
    font-weight: 600;
  }
  .choice:has(input:checked) {
    border-color: var(--primary);
    border-width: 3px;
    background: var(--surface-2);
  }
  .choice input {
    width: 1.25rem;
    height: 1.25rem;
    accent-color: var(--primary);
  }
</style>
