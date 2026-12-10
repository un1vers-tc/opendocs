<!--
  Ajustes → "Bloqueo con PIN": set, change or remove the PIN, show the
  recovery code once, choose the auto-lock time and lock now.
-->
<script lang="ts">
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { AUTO_LOCK_OPTIONS, removePin, setAutoLock, setPin } from "../../lib/api/lock";
  import { es } from "../../lib/i18n/es";
  import { appLock, lockApp } from "../../lib/lock.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;

  let editing = $state(false);
  let pin = $state("");
  let repeat = $state("");
  let errors = $state<{ pin?: string; repeat?: string }>({});
  let busy = $state(false);
  let recovery = $state<string | null>(null);
  let recoveryOpen = $state(false);
  let removeOpen = $state(false);
  let form: HTMLFormElement | undefined = $state();

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const clean = pin.trim();
    if (!/^\d{4,12}$/.test(clean)) {
      errors = { pin: fieldMessage("pin", "pin_format") };
    } else if (repeat.trim() !== clean) {
      errors = { repeat: t.pinMismatch };
    } else {
      errors = {};
    }
    if (errors.pin || errors.repeat) {
      form?.querySelector<HTMLElement>(`[name="${errors.pin ? "pin" : "pin_repeat"}"]`)?.focus();
      return;
    }
    busy = true;
    try {
      recovery = await setPin(clean);
      appLock.enabled = true;
      editing = false;
      pin = "";
      repeat = "";
      recoveryOpen = true;
      announce(t.pinSaved, "ok");
    } catch (raw) {
      const e = toApiError(raw);
      if (e.code === "invalid" && e.field === "pin" && e.reason) {
        errors = { pin: fieldMessage("pin", e.reason) };
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = false;
    }
  }

  async function remove(): Promise<void> {
    busy = true;
    try {
      await removePin();
      appLock.enabled = false;
      removeOpen = false;
      announce(t.pinRemoved, "ok");
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  async function chooseAutoLock(minutes: number): Promise<void> {
    try {
      await setAutoLock(minutes);
      appLock.autoLockMin = minutes;
      announce(t.autoLockSaved, "ok");
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }

  function closeRecovery(): void {
    recoveryOpen = false;
    recovery = null;
  }
</script>

<div class="card">
  <h3>{t.lockTitle}</h3>
  <p class="muted">{t.lockHelp}</p>
  <p><strong>{appLock.enabled ? t.lockOn : t.lockOff}</strong></p>

  {#if editing}
    <form bind:this={form} onsubmit={submit} novalidate>
      <Field
        label={t.newPin}
        name="pin"
        hint={t.newPinHint}
        type="password"
        inputmode="numeric"
        autocomplete="new-password"
        required
        bind:value={pin}
        error={errors.pin}
      />
      <Field
        label={t.repeatPin}
        name="pin_repeat"
        type="password"
        inputmode="numeric"
        autocomplete="new-password"
        required
        bind:value={repeat}
        error={errors.repeat}
      />
      <div class="actions">
        <Button type="submit" variant="primary" {busy}>{t.setPin}</Button>
        <Button onclick={() => ((editing = false), (errors = {}))}>{es.ui.cancel}</Button>
      </div>
    </form>
  {:else}
    <div class="actions">
      <Button variant={appLock.enabled ? "secondary" : "primary"} onclick={() => (editing = true)}>
        {appLock.enabled ? t.changePin : t.setPin}
      </Button>
      {#if appLock.enabled}
        <Button onclick={() => (removeOpen = true)}>{t.removePin}</Button>
        <Button onclick={() => void lockApp()}>{t.lockNow}</Button>
      {/if}
    </div>
  {/if}

  {#if appLock.enabled}
    <fieldset class="choices">
      <legend>{t.autoLock}</legend>
      {#each AUTO_LOCK_OPTIONS as minutes (minutes)}
        <label class="choice">
          <input
            type="radio"
            name="auto_lock"
            value={minutes}
            checked={appLock.autoLockMin === minutes}
            onchange={() => void chooseAutoLock(minutes)}
          />
          {t.autoLockOptions[minutes]}
        </label>
      {/each}
    </fieldset>
  {/if}
</div>

<Dialog bind:open={recoveryOpen} title={t.recoveryTitle} onclose={closeRecovery}>
  <p>{t.recoveryText}</p>
  <p class="code">{recovery}</p>
  <p><strong>{t.recoveryWarning}</strong></p>
  {#snippet actions()}
    <Button variant="primary" onclick={closeRecovery}>{t.recoveryDone}</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={removeOpen} title={t.removePin}>
  <p>{t.removeConfirm}</p>
  {#snippet actions()}
    <Button variant="danger" {busy} onclick={remove}>{t.removePin}</Button>
  {/snippet}
</Dialog>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  fieldset {
    border: none;
    padding: 0;
    margin: var(--space-3) 0 0;
  }
  legend {
    font-weight: 700;
    padding: 0;
    margin-bottom: var(--space-1);
  }
  .code {
    font-family: var(--font-mono, monospace);
    font-size: 1.75rem;
    font-weight: 700;
    letter-spacing: 0.1em;
  }
</style>
