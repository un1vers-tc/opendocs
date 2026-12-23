<!-- Ajustes → Privacidad: "Exportar todos mis datos" (GDPR portability). -->
<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import { chooseExportFolder, exportAllData } from "../../lib/api/files";
  import { savedMessage } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import { focusLater } from "../../lib/ui/focusLater";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  let busy = $state(false);
  let path = $state("");
  const phone = isPhone();
  /** A Google Drive folder was picked: ask before uploading everyone's data. */
  let confirmDrive = $state(false);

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

  async function save(): Promise<void> {
    confirmDrive = false;
    path = await exportAllData();
    announce(savedMessage(t.exportDone, path, phone), "ok");
  }

  const start = () =>
    work(async () => {
      const folder = await chooseExportFolder();
      if (!folder) return;
      if (folder.google_drive) {
        confirmDrive = true;
        void focusLater('[data-confirm="export-no"]');
        return;
      }
      await save();
    });
</script>

<h4>{t.exportTitle}</h4>
<p>{phone ? t.exportHelpPhone : t.exportHelp}</p>
<p class="muted">{t.exportWarning}</p>
{#if confirmDrive}
  <p role="alert" class="drive"><Icon name="cloud" /> {t.exportDrive}</p>
  <Button variant="danger" {busy} onclick={() => work(save)}>{t.exportDriveYes}</Button>
  <Button
    data-confirm="export-no"
    onclick={() => ((confirmDrive = false), void focusLater('[data-confirm="export-start"]'))}
  >
    {t.exportDriveNo}
  </Button>
{:else}
  <Button {busy} data-confirm="export-start" onclick={start}>{t.exportButton}</Button>
{/if}
{#if path && phone}
  <SavedFile {path} {phone} />
{:else if path}
  <p class="path">{t.exportDone.replace("{ruta}", path)}</p>
{/if}

<style>
  h4 {
    margin: var(--space-3) 0 var(--space-2);
  }
  .drive {
    font-weight: 600;
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--warn);
  }
  .path {
    font-weight: 700;
    overflow-wrap: anywhere;
  }
</style>
