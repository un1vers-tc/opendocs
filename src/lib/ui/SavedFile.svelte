<!--
  What to do with a file that was just saved: open it, send it (phones) or see
  its folder (computers). It stays on screen, unlike the toast, which is the
  one that announces the message.
-->
<script lang="ts">
  import { errorMessage } from "../api/errors";
  import { openOutputFolder } from "../api/files";
  import { fileNameOf, openSavedFile, shareSavedFile } from "../api/saved";
  import { isPhone } from "../api/sync";
  import { es } from "../i18n/es";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";
  import { announce } from "./toast.svelte";

  interface Props {
    path: string;
    /** «Abrir carpeta» shows the folder of Ajustes: only for files saved there. */
    folder?: boolean;
    phone?: boolean;
    /** Adds a «Quitar aviso» button (screens where the panel takes room from the work). */
    onclose?: () => void;
  }

  let { path, folder = true, phone = isPhone(), onclose }: Props = $props();
  const t = es.saved;
  let busy = $state(false);

  async function run(action: () => Promise<void>): Promise<void> {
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
</script>

<div class="saved">
  <p>
    <Icon name="ok" size={1.5} />
    <span>{t.title} <strong>{fileNameOf(path)}</strong></span>
  </p>
  <div class="saved-actions">
    {#if phone}
      <Button variant="primary" {busy} onclick={() => run(() => shareSavedFile(path))}>{t.share}</Button>
    {/if}
    <Button {busy} onclick={() => run(() => openSavedFile(path))}>{t.open}</Button>
    {#if folder && !phone}
      <Button {busy} onclick={() => run(openOutputFolder)}>{t.folder}</Button>
    {/if}
    {#if onclose}<Button onclick={onclose}>{t.close}</Button>{/if}
  </div>
</div>

<style>
  .saved {
    margin-block: var(--space-3);
    padding: var(--space-3);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: var(--ok-bg);
    color: var(--ok);
  }
  .saved :global(svg) {
    flex: none;
  }
  .saved p {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-2);
    overflow-wrap: anywhere;
  }
  .saved-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
