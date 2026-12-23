<!--
  Ajustes → "Copia de seguridad": make an encrypted copy, and bring one back
  (Elegir copia → contraseña → Comprobar → Fusionar o Restaurar).
-->
<script lang="ts">
  import {
    chooseBackupFile,
    exportBackup,
    inspectBackup,
    lastBackup,
    mergeBackup,
    MIN_PASSWORD_CHARS,
    needsReminder,
    restoreBackup,
    type BackupInfo,
  } from "../../lib/api/backup";
  import { errorMessage, toApiError } from "../../lib/api/errors";
  import { displayDate, todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { isWeakPassword } from "../../lib/password";
  import { focusLater } from "../../lib/ui/focusLater";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes.backup;
  const fill = (text: string, values: Record<string, string | number>) =>
    text.replace(/\{(\w+)\}/g, (_, key: string) => String(values[key] ?? ""));
  const dateOf = (ms: number) => displayDate(todayIso(new Date(ms)));

  let last = $state<number | null | undefined>(undefined);
  let busy = $state(false);

  // Making a copy.
  let making = $state(false);
  let password = $state("");
  let repeat = $state("");
  let show = $state(false);
  let errors = $state<{ password?: string; repeat?: string }>({});
  let saved = $state<string | null>(null);
  let savedDrive = $state(false);

  // Bringing one back.
  let fileName = $state<string | null>(null);
  let importPassword = $state("");
  let importError = $state<string | undefined>();
  let info = $state<BackupInfo | null>(null);
  let confirmOpen = $state(false);
  let confirmText = $state("");
  let confirmError = $state<string | undefined>();
  let restored = $state(false);

  $effect(() => {
    lastBackup()
      .then((value) => (last = value))
      .catch(() => (last = null));
  });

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

  function startMaking(): void {
    making = true;
    saved = null;
    void focusLater('[name="backup_password"]');
  }

  function stopMaking(): void {
    making = false;
    password = "";
    repeat = "";
    errors = {};
    void focusLater('[data-backup="make"]');
  }

  function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const tooEasy = [...password].length < MIN_PASSWORD_CHARS ? t.tooShort : isWeakPassword(password) ? t.weak : null;
    if (tooEasy) {
      errors = { password: tooEasy };
      void focusLater('[name="backup_password"]');
      return Promise.resolve();
    }
    if (repeat !== password) {
      errors = { repeat: t.mismatch };
      void focusLater('[name="backup_repeat"]');
      return Promise.resolve();
    }
    errors = {};
    return work(async () => {
      let result;
      try {
        result = await exportBackup(password);
      } catch (error) {
        // The backend also refuses passwords built from the contractor's details.
        if (!toApiError(error).code.startsWith("backup_password_")) throw error;
        errors = { password: errorMessage(error) };
        void focusLater('[name="backup_password"]');
        return;
      }
      if (!result) return;
      saved = result.path;
      savedDrive = result.google_drive;
      last = Date.now();
      announce(fill(t.saved, { ruta: result.path }), "ok");
      stopMaking();
    });
  }

  const choose = () =>
    work(async () => {
      const name = await chooseBackupFile();
      if (name === null) return;
      fileName = name; // empty: the phone did not say the file name
      info = null;
      importPassword = "";
      importError = undefined;
      restored = false;
      void focusLater('[name="backup_import_password"]');
    });

  function check(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!importPassword) {
      importError = t.passwordMissing;
      return Promise.resolve();
    }
    return work(async () => {
      try {
        info = await inspectBackup(importPassword);
        importError = undefined;
        void focusLater('[data-backup="summary"]');
      } catch (error) {
        info = null;
        importError = errorMessage(error);
        void focusLater('[name="backup_import_password"]');
      }
    });
  }

  const merge = () =>
    work(async () => {
      const report = await mergeBackup(importPassword);
      announce(fill(t.merged, { a: report.added, u: report.updated }), "ok");
      if (report.quarantined > 0) announce(fill(t.quarantined, { n: report.quarantined }), "error");
      fileName = null;
      info = null;
      importPassword = "";
    });

  function openConfirm(): void {
    confirmText = "";
    confirmError = undefined;
    confirmOpen = true;
  }

  const restore = () => {
    if (confirmText.trim().toUpperCase() !== t.confirmWord) {
      confirmError = t.confirmWrong;
      return;
    }
    return work(async () => {
      await restoreBackup(importPassword);
      confirmOpen = false;
      restored = true;
      info = null;
      fileName = null;
      importPassword = "";
      announce(t.restored, "ok");
      void focusLater('[data-backup="reload"]');
    });
  };
</script>

<div class="card">
  <h3>{t.title}</h3>
  <p>{t.help}</p>
  {#if last !== undefined}
    {#if needsReminder(last)}
      <p class="remind" role="status">
        <Icon name="warn" />
        {last === null ? t.never : `${fill(t.last, { fecha: dateOf(last) })} ${t.remind}`}
      </p>
    {:else if last !== null}
      <p class="muted">{fill(t.last, { fecha: dateOf(last) })}</p>
    {/if}
  {/if}

  {#if making}
    <form onsubmit={save} novalidate>
      <Field
        label={t.password}
        name="backup_password"
        type={show ? "text" : "password"}
        autocomplete="new-password"
        hint={t.passwordHint}
        error={errors.password}
        required
        bind:value={password}
      />
      <Field
        label={t.repeat}
        name="backup_repeat"
        type={show ? "text" : "password"}
        autocomplete="new-password"
        error={errors.repeat}
        required
        bind:value={repeat}
      />
      <label class="check"><input type="checkbox" bind:checked={show} /> {t.show}</label>
      <p class="warn"><span aria-hidden="true">✍️</span> {t.forgetWarning}</p>
      <Button type="submit" variant="primary" {busy}>{t.save}</Button>
      <Button onclick={stopMaking}>{t.cancel}</Button>
    </form>
  {:else}
    <Button variant="primary" data-backup="make" onclick={startMaking}>{t.make}</Button>
  {/if}
  {#if saved}
    <p class="path">{fill(t.saved, { ruta: saved })}</p>
    {#if savedDrive}<p class="muted">{t.savedDrive}</p>{/if}
  {/if}

  <h4>{t.importTitle}</h4>
  <p>{t.importHelp}</p>
  <Button {busy} onclick={choose}>{t.choose}</Button>
  {#if fileName !== null}
    <p class="path">{fileName ? fill(t.chosen, { nombre: fileName }) : t.chosenNoName}</p>
    <form onsubmit={check} novalidate>
      <Field
        label={t.password}
        name="backup_import_password"
        type="password"
        autocomplete="off"
        error={importError}
        required
        bind:value={importPassword}
      />
      <Button type="submit" {busy}>{t.check}</Button>
    </form>
  {/if}
  {#if info}
    <div class="summary" data-backup="summary" tabindex="-1">
      <p>
        <strong>
          {fill(t.summary, { fecha: dateOf(info.manifest.created_at), n: info.manifest.issued_invoices })}
        </strong>
      </p>
      {#if info.manifest.last_invoice}
        <p>
          {fill(t.lastInvoice, {
            numero: info.manifest.last_invoice.display_number,
            fecha: displayDate(info.manifest.last_invoice.issue_date),
          })}
        </p>
      {/if}
      {#if info.invoices_only_here > 0}
        <p class="remind" role="alert">
          <Icon name="warn" />
          {fill(t.onlyHere, { n: info.invoices_only_here })}
        </p>
      {/if}
      <p class="muted">{t.mergeHelp}</p>
      <Button variant="primary" {busy} onclick={merge}>{t.merge}</Button>
      <p class="muted">{t.restoreHelp}</p>
      <Button variant="danger" onclick={openConfirm}>{t.restore}</Button>
    </div>
  {/if}
  {#if restored}
    <p class="remind" role="status"><span aria-hidden="true">ℹ️</span> {t.talonario}</p>
    <Button variant="primary" data-backup="reload" onclick={() => location.reload()}>{t.reload}</Button>
  {/if}
</div>

<Dialog bind:open={confirmOpen} title={t.confirmTitle}>
  <p>{t.confirmText}</p>
  <Field
    label={t.confirmLabel}
    name="backup_confirm"
    autocomplete="off"
    error={confirmError}
    bind:value={confirmText}
  />
  {#snippet actions()}
    <Button variant="danger" {busy} onclick={restore}>{t.restore}</Button>
  {/snippet}
</Dialog>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  h4 {
    margin: var(--space-4) 0 var(--space-2);
  }
  .remind,
  .warn {
    font-weight: 600;
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--warn);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 44px;
  }
  .check input {
    width: 24px;
    height: 24px;
  }
  .path {
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .summary {
    margin-top: var(--space-3);
  }
</style>
