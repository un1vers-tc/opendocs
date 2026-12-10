<!--
  Ajustes → "Bloqueo con PIN": set, change or remove the PIN, show the
  recovery code once, choose the auto-lock time and lock now.
-->
<script lang="ts">
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import {
    AUTO_LOCK_OPTIONS,
    removePin,
    setAutoLock,
    setPin,
    type PinChange,
  } from "../../lib/api/lock";
  import { es } from "../../lib/i18n/es";
  import { appLock, lockApp } from "../../lib/lock.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;

  let editing = $state(false);
  let current = $state("");
  let pin = $state("");
  let repeat = $state("");
  let errors = $state<{ current?: string; pin?: string; repeat?: string }>({});
  let busy = $state(false);
  let recovery = $state<string | null>(null);
  let recoveryOpen = $state(false);
  let removeOpen = $state(false);
  let removeCurrent = $state("");
  let removeError = $state<string | undefined>();
  let form: HTMLFormElement | undefined = $state();

  /** Message for a refused current PIN, or undefined when it was accepted. */
  function refusal(change: PinChange): string | undefined {
    if (change.result === "wrong") return es.lock.wrong.replace("{n}", String(change.tries_left));
    if (change.result === "wait") return es.lock.wait.replace("{s}", String(change.seconds));
    return undefined;
  }

  function currentError(raw: unknown): string | undefined {
    const e = toApiError(raw);
    return e.code === "invalid" && e.field === "current_pin" && e.reason
      ? fieldMessage("current_pin", e.reason)
      : undefined;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const clean = pin.trim();
    if (appLock.enabled && !current.trim()) {
      errors = { current: fieldMessage("current_pin", "required") };
    } else if (!/^\d{4,12}$/.test(clean)) {
      errors = { pin: fieldMessage("pin", "pin_format") };
    } else if (repeat.trim() !== clean) {
      errors = { repeat: t.pinMismatch };
    } else {
      errors = {};
    }
    if (errors.current || errors.pin || errors.repeat) {
      focusField(errors.current ? "current_pin" : errors.pin ? "pin" : "pin_repeat");
      return;
    }
    busy = true;
    try {
      const change = await setPin(appLock.enabled ? current : null, clean);
      if (change.result !== "ok") {
        errors = { current: refusal(change) };
        focusField("current_pin");
        return;
      }
      recovery = change.recovery_code;
      appLock.enabled = true;
      editing = false;
      current = "";
      pin = "";
      repeat = "";
      recoveryOpen = true;
      announce(t.pinSaved, "ok");
    } catch (raw) {
      const e = toApiError(raw);
      const wrongCurrent = currentError(raw);
      if (wrongCurrent) {
        errors = { current: wrongCurrent };
        focusField("current_pin");
      } else if (e.code === "invalid" && e.field === "pin" && e.reason) {
        errors = { pin: fieldMessage("pin", e.reason) };
        focusField("pin");
      } else {
        announce(errorMessage(e), "error");
      }
    } finally {
      busy = false;
    }
  }

  function focusField(name: string): void {
    form?.querySelector<HTMLElement>(`[name="${name}"]`)?.focus();
  }

  async function remove(): Promise<void> {
    if (!removeCurrent.trim()) {
      removeError = fieldMessage("current_pin", "required");
      return;
    }
    busy = true;
    try {
      const change = await removePin(removeCurrent);
      removeError = refusal(change);
      if (removeError) return;
      appLock.enabled = false;
      removeOpen = false;
      removeCurrent = "";
      announce(t.pinRemoved, "ok");
    } catch (error) {
      removeError = currentError(error);
      if (!removeError) announce(errorMessage(error), "error");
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
      {#if appLock.enabled}
        <Field
          label={t.currentPin}
          name="current_pin"
          hint={t.currentPinHint}
          type="password"
          inputmode="numeric"
          autocomplete="current-password"
          required
          bind:value={current}
          error={errors.current}
        />
      {/if}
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
        <Button onclick={() => ((editing = false), (errors = {}), (current = ""))}>{es.ui.cancel}</Button>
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

<Dialog
  bind:open={removeOpen}
  title={t.removePin}
  onclose={() => ((removeCurrent = ""), (removeError = undefined))}
>
  <p>{t.removeConfirm}</p>
  <Field
    label={t.currentPin}
    name="remove_current_pin"
    type="password"
    inputmode="numeric"
    autocomplete="current-password"
    required
    bind:value={removeCurrent}
    error={removeError}
  />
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
