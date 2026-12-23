<!--
  Ajustes → «Ayuda de IA (opcional)» (task 5.5): service address, model and
  the user's own API key; off by default. «Activar» saves and then asks for
  consent on a screen that names the host; the consent is stored with its
  date. «Retirar el permiso» turns it off and deletes the key.
-->
<script lang="ts">
  import { aiConsent, aiRevoke, aiSave, aiStatus, type AiStatus } from "../../lib/api/ai";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { displayDate } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  type FieldName = "ai_endpoint" | "ai_model" | "ai_api_key";

  const t = es.ajustes.ai;
  const uid = $props.id();

  let status = $state<AiStatus | null>(null);
  let endpoint = $state("");
  let model = $state("");
  let apiKey = $state("");
  let errors = $state<Partial<Record<FieldName, string>>>({});
  let busy = $state(false);
  let consentOpen = $state(false);
  let form: HTMLFormElement | undefined = $state();

  const statusText = $derived(
    status?.enabled
      ? t.on.replace("{host}", status.host).replace("{fecha}", displayDate(status.consent_at))
      : status?.host
        ? t.pending
        : t.off,
  );
  /** Plain http:// on the local network: said in the status and in the consent. */
  const insecureText = $derived(
    status?.host && !status.secure ? t.insecure.replace("{host}", status.host) : "",
  );

  function show(next: AiStatus): void {
    status = next;
    endpoint = next.endpoint;
    model = next.model;
    apiKey = "";
  }

  $effect(() => {
    aiStatus()
      .then(show)
      .catch(() => (status = null));
  });

  /** Saves the form; false (with the error shown) if it was refused. */
  async function store(): Promise<boolean> {
    errors = {};
    try {
      show(await aiSave(endpoint, model, apiKey.trim() ? apiKey : null));
      return true;
    } catch (raw) {
      const e = toApiError(raw);
      if (e.code === "invalid" && e.field?.startsWith("ai_") && e.reason) {
        errors = { [e.field]: fieldMessage(e.field, e.reason) };
        form?.querySelector<HTMLElement>(`[name="${e.field}"]`)?.focus();
      } else {
        announce(errorMessage(e), "error");
      }
      return false;
    }
  }

  async function work(action: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    void work(async () => {
      if (await store()) announce(t.saved, "ok");
    });
  }

  /** Saves first, so the consent names the host that was just saved. */
  const activate = () =>
    work(async () => {
      if (await store()) consentOpen = true;
    });

  const consent = () =>
    work(async () => {
      if (!status?.host) return;
      show(await aiConsent(status.host));
      consentOpen = false;
      announce(t.consentGiven.replace("{host}", status.host), "ok");
    });

  const revoke = () =>
    work(async () => {
      show(await aiRevoke());
      announce(t.revoked, "ok");
    });
</script>

<div class="card">
  <h3>{t.title}</h3>
  <p class="muted">{t.help}</p>
  <p class="muted">{t.format}</p>
  <p><strong>{statusText}</strong></p>
  {#if insecureText}
    <p class="warning"><Icon name="warn" /> {insecureText}</p>
  {/if}

  <form bind:this={form} onsubmit={submit} novalidate>
    <Field
      label={t.endpoint}
      name="ai_endpoint"
      hint={t.endpointHint}
      type="url"
      inputmode="url"
      autocomplete="off"
      spellcheck="false"
      required
      bind:value={endpoint}
      error={errors.ai_endpoint}
    />
    <Field
      label={t.model}
      name="ai_model"
      hint={t.modelHint}
      autocomplete="off"
      spellcheck="false"
      required
      bind:value={model}
      error={errors.ai_model}
    />
    <Field
      label={t.apiKey}
      name="ai_api_key"
      hint="{status?.has_key ? t.keySaved : t.noKey} {t.apiKeyHint}{status?.local ? ` ${t.apiKeyLocal}` : ''}"
      type="password"
      autocomplete="off"
      spellcheck="false"
      bind:value={apiKey}
      error={errors.ai_api_key}
    />
    <div class="actions">
      <Button type="submit" {busy}>{t.save}</Button>
      {#if !status?.enabled}
        <Button variant="primary" {busy} onclick={activate}>{t.activate}</Button>
      {/if}
      {#if status?.enabled || status?.has_key}
        <Button variant="danger" {busy} onclick={revoke}>{t.revoke}</Button>
      {/if}
    </div>
  </form>
</div>

<Dialog
  bind:open={consentOpen}
  role="alertdialog"
  title={t.consentTitle.replace("{host}", status?.host ?? "")}
  describedby="{uid}-consent"
  closeLabel={es.ui.cancel}
>
  <div id="{uid}-consent">
    <p>{t.consentIntro.replace("{host}", status?.host ?? "")}</p>
    <ul>
      {#each t.consentItems as item (item)}
        <li>{item}</li>
      {/each}
    </ul>
    {#if insecureText}
      <p class="warning"><Icon name="warn" /> {insecureText}</p>
    {/if}
    <p><strong>{t.consentNever}</strong></p>
  </div>
  <p>{t.consentProvider.replace("{host}", status?.host ?? "")}</p>
  <p>{t.consentRevoke}</p>
  {#snippet actions()}
    <Button variant="primary" {busy} onclick={consent}>{t.consentYes}</Button>
  {/snippet}
</Dialog>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  .warning {
    padding: var(--space-2) var(--space-3);
    border: 2px solid var(--danger);
    border-left-width: 6px;
    border-radius: var(--radius);
    font-weight: 600;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
