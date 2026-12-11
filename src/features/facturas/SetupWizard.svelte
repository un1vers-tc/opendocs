<!--
  First run: the contractor's own details (RD 1619/2012 art. 6: name, NIF and
  address of the issuer), the usual IRPF and this device's name. One page,
  checked as the user types nothing; errors appear when they press "Guardar".
-->
<script lang="ts">
  import { tick } from "svelte";
  import { completeSetup } from "../../lib/api/facturas";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import OutputFolderSettings from "../ajustes/OutputFolderSettings.svelte";
  import IssuerFields from "./IssuerFields.svelte";
  import { checkIssuer, emptyIssuer, ISSUER_ORDER } from "./issuer";

  let { ondone }: { ondone: () => void } = $props();
  const t = es.facturas.wizard;

  /** Usual IRPF rates in basis points (0 %, 1 %, 7 %, 15 %). */
  const IRPF_OPTIONS = [0, 100, 700, 1500] as const;
  /** Form order: the first field with an error gets the focus. */
  const ORDER = [...ISSUER_ORDER, "device_name"] as const;

  let issuer = $state(emptyIssuer());
  let irpf = $state(0);
  let deviceName = $state(t.deviceDefault);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  function check(): Record<string, string> {
    const found = checkIssuer(issuer);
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
    <IssuerFields bind:issuer {errors} />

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

    <OutputFolderSettings inWizard />

    <p class="muted">{t.numberingNote}</p>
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
</style>
