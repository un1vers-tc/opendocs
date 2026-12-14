<!--
  «Acerca de»: version, licence, copyright, and the buttons that open the
  licence texts bundled with the app (task 5.8b, REVIEW-phase0 M2).
-->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { getAppInfo, type AppInfo } from "../../lib/api/app";
  import Button from "../../lib/ui/Button.svelte";
  import LicenseDialog from "./LicenseDialog.svelte";

  const t = es.ajustes;
  let info = $state<AppInfo | null>(null);
  let ownOpen = $state(false);
  let thirdPartyOpen = $state(false);

  $effect(() => {
    getAppInfo()
      .then((value) => (info = value))
      .catch(() => (info = null));
  });
</script>

<div class="card">
  <h3>{t.about}</h3>
  <dl>
    <dt>{t.version}</dt>
    <dd>{info?.version ?? "—"}</dd>
    <dt>{t.license}</dt>
    <dd>{info?.license ?? "GPL-3.0-or-later"}. {t.licenseDetail}</dd>
  </dl>
  <p class="muted small">{t.copyright} {t.trademarks}</p>
  <div class="actions">
    <Button onclick={() => (ownOpen = true)}>{t.viewLicense}</Button>
    <Button onclick={() => (thirdPartyOpen = true)}>{t.viewThirdParty}</Button>
  </div>
</div>

<LicenseDialog bind:open={ownOpen} kind="own" />
<LicenseDialog bind:open={thirdPartyOpen} kind="thirdParty" />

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

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
</style>
