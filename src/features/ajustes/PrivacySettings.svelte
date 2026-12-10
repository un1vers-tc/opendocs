<!-- Ajustes → Privacidad: "Exportar todos mis datos" (GDPR portability). -->
<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import { exportAllData } from "../../lib/api/files";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  let busy = $state(false);
  let path = $state("");

  async function run(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      path = await exportAllData();
      announce(t.exportDone.replace("{ruta}", path), "ok");
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<h4>{t.exportTitle}</h4>
<p>{t.exportHelp}</p>
<p class="muted">{t.exportWarning}</p>
<Button {busy} onclick={run}>{t.exportButton}</Button>
{#if path}<p class="path">{t.exportDone.replace("{ruta}", path)}</p>{/if}

<style>
  h4 {
    margin: var(--space-3) 0 var(--space-2);
  }
  .path {
    font-weight: 700;
    overflow-wrap: anywhere;
  }
</style>
