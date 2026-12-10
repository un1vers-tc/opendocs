<!--
  Ajustes → "Tus datos": the contractor's details. Issued documents keep the
  snapshot taken when they were issued, so editing here never changes them.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { getIssuer, saveIssuer } from "../../lib/api/facturas";
  import type { Issuer } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import IssuerFields from "../facturas/IssuerFields.svelte";
  import { checkIssuer, ISSUER_ORDER } from "../facturas/issuer";

  const t = es.ajustes;
  const w = es.facturas.wizard;

  let issuer = $state<Issuer | null>(null);
  let loaded = $state(false);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  $effect(() => {
    getIssuer()
      .then((value) => (issuer = value))
      .catch((error: unknown) => announce(errorMessage(error), "error"))
      .finally(() => (loaded = true));
  });

  async function report(found: Record<string, string>): Promise<boolean> {
    errors = found;
    const fields = ISSUER_ORDER.filter((field) => found[field]);
    if (fields.length === 0) return false;
    announce(fields.length === 1 ? w.fixOne : w.fixMany.replace("{n}", String(fields.length)), "error");
    await tick();
    form?.querySelector<HTMLElement>(`[name="${fields[0]}"]`)?.focus();
    return true;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!issuer || busy || (await report(checkIssuer(issuer)))) return;
    busy = true;
    try {
      issuer = await saveIssuer($state.snapshot(issuer));
      announce(t.dataSaved, "ok");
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
  <h3>{t.yourData}</h3>
  {#if !loaded}
    <p>{es.facturas.loading}</p>
  {:else if issuer}
    <p class="muted">{t.yourDataHelp}</p>
    <form bind:this={form} onsubmit={submit} novalidate>
      <IssuerFields bind:issuer {errors} legend={t.yourData} />
      <Button type="submit" variant="primary" {busy}>{t.saveData}</Button>
    </form>
  {:else}
    <p>{t.noIssuer}</p>
  {/if}
</div>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
</style>
