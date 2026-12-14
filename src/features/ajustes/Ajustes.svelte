<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { getAppInfo, type AppInfo } from "../../lib/api/app";
  import ThemeToggle from "../../lib/ui/ThemeToggle.svelte";
  import SyncSettings from "../sync/SyncSettings.svelte";
  import AiSettings from "./AiSettings.svelte";
  import BackupSettings from "./BackupSettings.svelte";
  import IssuerSettings from "./IssuerSettings.svelte";
  import LockSettings from "./LockSettings.svelte";
  import StyleSettings from "./StyleSettings.svelte";
  import NumberingSettings from "./NumberingSettings.svelte";
  import OutputFolderSettings from "./OutputFolderSettings.svelte";
  import PrivacySettings from "./PrivacySettings.svelte";
  import TaxSettingsForm from "./TaxSettingsForm.svelte";
  import TextSizePicker from "./TextSizePicker.svelte";

  let info = $state<AppInfo | null>(null);

  $effect(() => {
    getAppInfo()
      .then((value) => (info = value))
      .catch(() => (info = null));
  });
</script>

<section>
  <h2>{es.ajustes.title}</h2>

  <IssuerSettings />
  <TaxSettingsForm />
  <NumberingSettings />
  <StyleSettings />
  <OutputFolderSettings />
  <LockSettings />
  <SyncSettings />
  <BackupSettings />
  <AiSettings />

  <div class="card">
    <h3>{es.ajustes.appearance}</h3>
    <p class="muted">{es.ajustes.appearanceHelp}</p>
    <ThemeToggle />
    <TextSizePicker />
  </div>


  <div class="card">
    <h3>{es.ajustes.legal}</h3>
    <p><strong>{es.ajustes.verifactuNotice}</strong></p>
    <p class="muted">{es.ajustes.legalDetail}</p>
  </div>

  <div class="card">
    <h3>{es.ajustes.privacy}</h3>
    <ul>
      {#each es.ajustes.privacyItems as item (item)}
        <li>{item}</li>
      {/each}
    </ul>
    <PrivacySettings />
  </div>

  <div class="card">
    <h3>{es.ajustes.about}</h3>
    <dl>
      <dt>{es.ajustes.version}</dt>
      <dd>{info?.version ?? "—"}</dd>
      <dt>{es.ajustes.license}</dt>
      <dd>{info?.license ?? "GPL-3.0-or-later"}. {es.ajustes.licenseDetail}</dd>
    </dl>
    <p class="muted small">{es.ajustes.copyright} {es.ajustes.trademarks}</p>
  </div>
</section>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-1) var(--space-3);
    margin: 0;
  }

  dt {
    font-weight: 600;
  }

  dd {
    margin: 0;
  }

  .small {
    margin: var(--space-3) 0 0;
    font-size: 0.9375rem;
  }
</style>
