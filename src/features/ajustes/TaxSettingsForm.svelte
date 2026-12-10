<!--
  Ajustes → "Impuestos y facturas": VAT rates, the IRPF rates offered on each
  invoice and the default one, the reverse-charge wording, the reduced-VAT
  note, the payment term and the footer (docs/COMPLIANCE.md §1).
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import {
    getInvoiceSettings,
    getTaxSettings,
    saveInvoiceSettings,
    saveTaxSettings,
  } from "../../lib/api/facturas";
  import { es } from "../../lib/i18n/es";
  import { formatPercent, parseScaled } from "../../lib/numbers";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  const w = es.facturas.wizard;
  /** IRPF rates usual for a self-employed contractor (basis points). */
  const USUAL_IRPF = [0, 100, 700, 1500];
  const ORDER = ["iva_general", "iva_reducido", "irpf_options", "isp_legend", "payment_terms_days"];
  const MAX_RATE_BP = 10_000;
  const MAX_DAYS = 365;

  let loaded = $state(false);
  let ivaGeneral = $state("");
  let ivaReducido = $state("");
  let offered = $state<number[]>([]);
  let irpfOptions = $state<number[]>([]);
  let irpfDefault = $state(0);
  let ispLegend = $state("");
  let reducidoNote = $state("");
  let paymentDays = $state("");
  let footer = $state("");
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  const checked = $derived([...irpfOptions].sort((a, b) => a - b));

  $effect(() => {
    Promise.all([getTaxSettings(), getInvoiceSettings()])
      .then(([tax, invoice]) => {
        ivaGeneral = formatPercent(tax.iva_general_bp);
        ivaReducido = formatPercent(tax.iva_reducido_bp);
        offered = [...new Set([...USUAL_IRPF, ...tax.irpf_options_bp])].sort((a, b) => a - b);
        irpfOptions = [...tax.irpf_options_bp];
        irpfDefault = tax.irpf_default_bp;
        ispLegend = tax.isp_legend;
        reducidoNote = tax.reducido_note;
        paymentDays = invoice.payment_terms_days === null ? "" : String(invoice.payment_terms_days);
        footer = invoice.footer_note;
        loaded = true;
      })
      .catch((error: unknown) => announce(errorMessage(error), "error"));
  });

  // The default rate must be one of the offered ones.
  $effect(() => {
    if (checked.length > 0 && !checked.includes(irpfDefault)) irpfDefault = checked[0] ?? 0;
  });

  function rate(field: string, text: string, found: Record<string, string>): number {
    const parsed = parseScaled(text, 2);
    if (!parsed.ok) {
      found[field] = fieldMessage(field, parsed.error === "empty" ? "required" : parsed.error);
      return 0;
    }
    if (parsed.value < 0 || parsed.value > MAX_RATE_BP) found[field] = fieldMessage(field, "invalid_rate");
    return parsed.value;
  }

  function days(found: Record<string, string>): number | null {
    const text = paymentDays.trim();
    if (!text) return null;
    const value = /^\d{1,3}$/.test(text) ? Number(text) : NaN;
    if (Number.isNaN(value) || value > MAX_DAYS) {
      found.payment_terms_days = fieldMessage("payment_terms_days", "format");
    }
    return value;
  }

  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const fields = ORDER.filter((field) => found[field]);
    if (fields.length === 0) return false;
    announce(fields.length === 1 ? w.fixOne : w.fixMany.replace("{n}", String(fields.length)), "error");
    await tick();
    form?.querySelector<HTMLElement>(`[name="${fields[0]}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const found: Record<string, string> = {};
    const general = rate("iva_general", ivaGeneral, found);
    const reducido = rate("iva_reducido", ivaReducido, found);
    if (checked.length === 0) found.irpf_options = fieldMessage("irpf_options", "required");
    if (!ispLegend.trim()) found.isp_legend = fieldMessage("isp_legend", "required");
    const terms = days(found);
    if (await report(found)) return;
    busy = true;
    try {
      await saveTaxSettings({
        iva_general_bp: general,
        iva_reducido_bp: reducido,
        irpf_options_bp: checked,
        irpf_default_bp: irpfDefault,
        isp_legend: ispLegend,
        reducido_note: reducidoNote,
      });
      await saveInvoiceSettings({ payment_terms_days: terms, footer_note: footer });
      announce(t.taxesSaved, "ok");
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

<div class="card">
  <h3>{t.taxes}</h3>
  {#if loaded}
    <p class="muted">{t.taxesHelp}</p>
    <form bind:this={form} onsubmit={submit} novalidate>
      <div class="row">
        <Field
          label={t.ivaGeneral}
          name="iva_general"
          hint={t.ivaHint}
          inputmode="decimal"
          required
          bind:value={ivaGeneral}
          error={errors.iva_general}
        />
        <Field
          label={t.ivaReducido}
          name="iva_reducido"
          inputmode="decimal"
          required
          bind:value={ivaReducido}
          error={errors.iva_reducido}
        />
      </div>

      <fieldset
        class="choices"
        aria-describedby={errors.irpf_options ? "irpf-options-error" : undefined}
      >
        <legend>{t.irpfOptions}</legend>
        {#each offered as value (value)}
          <label class="choice">
            <input type="checkbox" name="irpf_options" {value} bind:group={irpfOptions} />
            {formatPercent(value)} %
          </label>
        {/each}
        {#if errors.irpf_options}
          <p id="irpf-options-error" class="error">
            <span aria-hidden="true">⚠</span>
            <span class="sr-only">{es.ui.errorPrefix}</span>
            {errors.irpf_options}
          </p>
        {/if}
      </fieldset>

      {#if checked.length > 0}
        <fieldset class="choices">
          <legend>{t.irpfDefault}</legend>
          {#each checked as value (value)}
            <label class="choice">
              <input type="radio" name="irpf_default" {value} bind:group={irpfDefault} />
              {formatPercent(value)} %
            </label>
          {/each}
        </fieldset>
      {/if}

      <Field
        label={t.ispLegend}
        name="isp_legend"
        hint={t.ispHint}
        multiline
        required
        bind:value={ispLegend}
        error={errors.isp_legend}
      />
      <Field
        label={t.reducidoNote}
        name="reducido_note"
        hint={t.reducidoHint}
        multiline
        bind:value={reducidoNote}
      />
      <Field
        label={t.paymentDays}
        name="payment_terms_days"
        hint={t.paymentDaysHint}
        inputmode="numeric"
        bind:value={paymentDays}
        error={errors.payment_terms_days}
      />
      <Field label={t.footer} name="footer_note" multiline bind:value={footer} />

      <Button type="submit" variant="primary" {busy}>{t.saveTaxes}</Button>
    </form>
  {:else}
    <p>{es.facturas.loading}</p>
  {/if}
</div>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3) var(--space-4);
    margin: 0 0 var(--space-3);
  }
  legend {
    font-weight: 700;
    padding: 0 var(--space-2);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-3);
  }
  .row > :global(*) {
    flex: 1 1 12rem;
  }
  .error {
    flex-basis: 100%;
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }
</style>
