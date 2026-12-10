<!--
  Shown instead of the app while it is locked with the PIN. The PIN field
  accepts paste (WCAG 3.3.8); errors are plain text next to the field.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage, toApiError, fieldMessage } from "../lib/api/errors";
  import { recoverPin, unlock, type Unlock } from "../lib/api/lock";
  import { es } from "../lib/i18n/es";
  import { appLock } from "../lib/lock.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Field from "../lib/ui/Field.svelte";
  import { announce } from "../lib/ui/toast.svelte";

  const t = es.lock;

  let mode = $state<"pin" | "recovery">("pin");
  let pin = $state("");
  let code = $state("");
  let error = $state<string | null>(
    appLock.waitSeconds > 0 ? t.wait.replace("{s}", String(appLock.waitSeconds)) : null,
  );
  let busy = $state(false);
  let form: HTMLFormElement | undefined = $state();

  async function focusField(): Promise<void> {
    await tick();
    form?.querySelector<HTMLInputElement>("input")?.focus();
  }

  $effect(() => {
    void focusField();
  });

  function explain(result: Unlock, wrong: string): string | null {
    if (result.result === "wrong") return wrong.replace("{n}", String(result.tries_left));
    if (result.result === "wait") return t.wait.replace("{s}", String(result.seconds));
    return null;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const recovering = mode === "recovery";
      const result = recovering ? await recoverPin(code) : await unlock(pin);
      if (result.result === "ok") {
        if (recovering) appLock.enabled = false;
        appLock.waitSeconds = 0;
        appLock.locked = false;
        announce(recovering ? t.recovered : t.unlocked, "ok");
        return;
      }
      error = explain(result, recovering ? t.wrongCode : t.wrong);
      if (result.result === "wait") appLock.waitSeconds = result.seconds;
      pin = "";
      await focusField();
    } catch (raw) {
      const e = toApiError(raw);
      error = e.code === "invalid" && e.field && e.reason ? fieldMessage(e.field, e.reason) : errorMessage(e);
      await focusField();
    } finally {
      busy = false;
    }
  }

  async function switchMode(): Promise<void> {
    mode = mode === "pin" ? "recovery" : "pin";
    error = null;
    await focusField();
  }
</script>

<main id="contenido" class="lock" tabindex="-1">
  <h1>{t.title}</h1>
  <form bind:this={form} onsubmit={submit} novalidate>
    {#if mode === "pin"}
      <p>{t.intro}</p>
      <Field
        label={t.pin}
        name="pin"
        type="password"
        inputmode="numeric"
        autocomplete="current-password"
        required
        bind:value={pin}
        {error}
      />
      <Button type="submit" variant="primary" big {busy}>{t.unlock}</Button>
    {:else}
      <p>{t.recoveryIntro}</p>
      <Field
        label={t.recoveryCode}
        name="recovery_code"
        hint={t.recoveryHint}
        autocapitalize="characters"
        autocomplete="off"
        spellcheck={false}
        required
        bind:value={code}
        {error}
      />
      <Button type="submit" variant="primary" big {busy}>{t.recover}</Button>
    {/if}
  </form>
  <button type="button" class="link-button" onclick={switchMode}>
    {mode === "pin" ? t.forgot : t.backToPin}
  </button>
</main>

<style>
  .lock {
    max-width: 30rem;
    margin: 0 auto;
    padding: var(--space-5, 3rem) var(--space-3);
  }
  .lock:focus {
    outline: none;
  }
  h1 {
    font-size: 1.75rem;
    color: var(--primary-text);
  }
  form {
    margin-bottom: var(--space-4);
  }
</style>
