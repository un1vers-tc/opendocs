<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import ThemeToggle from "../../lib/ui/ThemeToggle.svelte";
  import SyncSettings from "../sync/SyncSettings.svelte";
  import ColorPicker from "./ColorPicker.svelte";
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
  import AboutSettings from "./AboutSettings.svelte";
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
    <ColorPicker />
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

  <AboutSettings />
</section>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
</style>
