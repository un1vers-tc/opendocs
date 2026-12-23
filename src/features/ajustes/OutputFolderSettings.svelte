<!--
  Ajustes → "Carpeta de los documentos": where PDF and .docx files go. Says
  plainly when the folder syncs with Google Drive (docs/PRIVACIDAD.md).
-->
<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import {
    chooseOutputFolder,
    openOutputFolder,
    outputFolder,
    resetOutputFolder,
    type OutputFolder,
  } from "../../lib/api/files";
  import { isPhone } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    /** First-use wizard: only the proposal and «Cambiar carpeta». */
    inWizard?: boolean;
    phone?: boolean;
  }

  let { inWizard = false, phone = isPhone() }: Props = $props();
  const t = es.ajustes;

  let folder = $state<OutputFolder | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (phone) return;
    outputFolder()
      .then((value) => (folder = value))
      .catch(() => (folder = null));
  });

  async function run(action: () => Promise<OutputFolder | null | void>, done?: string): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      const result = await action();
      if (result) {
        folder = result;
        if (done) announce(done, "ok");
      }
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

{#if phone}
  <!-- Android keeps the folder private to the app: there is nothing to pick or to open. -->
  {#if !inWizard}
    <div class="card">
      <h3>{t.folderTitle}</h3>
      <p>{t.folderPhone}</p>
    </div>
  {/if}
{:else if folder || !inWizard}
<div class="card">
  <h3>{t.folderTitle}</h3>
  <p class="muted">{t.folderHelp}</p>
  {#if folder}
    <p class="path">{folder.path}</p>
    {#if !folder.chosen}<p>{t.folderProposed}</p>{/if}
    {#if folder.google_drive}
      <p class="note"><Icon name="cloud" /> {t.folderDrive}</p>
    {/if}
    <div class="actions">
      <Button {busy} onclick={() => run(chooseOutputFolder, t.folderSaved)}>{t.changeFolder}</Button>
      {#if !inWizard}
        <Button {busy} onclick={() => run(openOutputFolder)}>{t.openFolder}</Button>
      {/if}
      {#if folder.chosen}
        <Button {busy} onclick={() => run(resetOutputFolder, t.folderSaved)}>{t.resetFolder}</Button>
      {/if}
    </div>
  {:else if !inWizard}
    <p>{es.facturas.loading}</p>
  {/if}
</div>
{/if}

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  .path {
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .note {
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--primary);
    background: var(--surface-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
