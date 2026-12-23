<!--
  Ajustes → «Sincronizar con el móvil»: linked devices, «Sincronizar ahora»,
  pairing (QR on the computer, pasted code on the phone), sync alerts and the
  talonario (who numbers invoices; bring it here or recover it).
-->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { errorMessage } from "../../lib/api/errors";
  import {
    bringTalonario,
    cancelTalonarioRequest,
    isPhone,
    listDevices,
    markAlertRead,
    pairWithCode,
    recoverTalonario,
    recoveryPreview,
    RECOVERY_WORD,
    syncAlerts,
    syncNow,
    syncStatus,
    talonario,
    unlinkDevice,
    SYNC_CHANGED,
    type DeviceView,
    type PeerOutcome,
    type RecoveryPreview,
    type SyncAlert,
    type SyncStatus,
    type Talonario,
  } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { focusLater } from "../../lib/ui/focusLater";
  import { announce } from "../../lib/ui/toast.svelte";
  import PairDialog from "./PairDialog.svelte";
  import QrScanner from "./QrScanner.svelte";
  import { canScan, isPairingCode, type CameraProblem } from "./qr";

  interface Props {
    /** Phone layout and pairing by code (detected from the web view by default). */
    phone?: boolean;
    /** Offer «Escanear el código QR» (when the web view can open a camera). */
    camera?: boolean;
  }

  let { phone = isPhone(), camera = canScan() }: Props = $props();

  const t = es.sync;
  const tt = es.sync.talonario;
  const fill = (text: string, values: Record<string, string | number>) =>
    text.replace(/\{(\w+)\}/g, (_, key: string) => String(values[key] ?? ""));
  const when = (ms: number) =>
    new Date(ms).toLocaleString("es-ES", { dateStyle: "short", timeStyle: "short" });

  let status = $state<SyncStatus | null>(null);
  let devices = $state<DeviceView[]>([]);
  let alerts = $state<SyncAlert[]>([]);
  let talon = $state<Talonario | null>(null);
  let results = $state<PeerOutcome[]>([]);
  let syncing = $state(false);
  let busy = $state(false);

  let pairOpen = $state(false);
  let phoneOpen = $state(false);
  let code = $state("");
  let deviceName = $state(t.deviceNameDefault);
  let codeError = $state<string | null>(null);
  let scanning = $state(false);

  let unlinking = $state<DeviceView | null>(null);
  let unlinkOpen = $state(false);
  let recoverOpen = $state(false);
  let recoverText = $state("");
  let recoverError = $state<string | null>(null);
  let preview = $state<RecoveryPreview | null>(null);

  const holderName = $derived(talon?.holder_name ?? t.unknownDevice);
  const blocking = $derived(alerts.some((alert) => alert.blocking));

  async function load(): Promise<void> {
    const [s, d, a, h] = await Promise.all([
      syncStatus().catch(() => null),
      listDevices().catch(() => []),
      syncAlerts().catch(() => []),
      talonario().catch(() => null),
    ]);
    status = s;
    devices = d;
    alerts = a;
    talon = h;
  }

  $effect(() => {
    void load();
    let stop: (() => void) | undefined;
    let gone = false;
    listen(SYNC_CHANGED, () => void load())
      .then((unlisten) => (gone ? unlisten() : (stop = unlisten)))
      .catch(() => {});
    return () => {
      gone = true;
      stop?.();
    };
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

  function outcome(peer: PeerOutcome): string {
    const error = peer.code ? errorMessage({ code: peer.code }) : "";
    return fill(t.results[peer.result], { nombre: peer.name, error });
  }

  async function sync(): Promise<void> {
    if (syncing) return;
    syncing = true;
    try {
      const summary = await syncNow();
      results = summary.devices;
      announce(results.map(outcome).join(" ") || t.nothingToSync, "ok");
      await load();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      syncing = false;
    }
  }

  function askUnlink(device: DeviceView): void {
    unlinking = device;
    unlinkOpen = true;
  }

  const unlink = () =>
    work(async () => {
      if (!unlinking) return;
      const name = unlinking.name;
      const result = await unlinkDevice(unlinking.device_id);
      unlinkOpen = false;
      announce(`${fill(t.unlinked, { nombre: name })}${result.held_talonario ? ` ${t.unlinkedHolder}` : ""}`, "ok");
      await load();
    });

  const pairPhone = (event: SubmitEvent) => {
    event.preventDefault();
    return work(async () => {
      if (!code.trim()) {
        codeError = errorMessage({ code: "pairing_code_invalid" });
        return;
      }
      try {
        const computer = await pairWithCode(code.trim(), deviceName.trim() || t.deviceNameDefault);
        codeError = null;
        code = "";
        phoneOpen = false;
        announce(fill(t.pairedPhone, { nombre: computer.name }), "ok");
        await load();
      } catch (error) {
        codeError = errorMessage(error);
      }
    });
  };

  function startScan(): void {
    codeError = null;
    scanning = true;
    void focusLater('[data-pair="stop-scan"]');
  }

  function scanned(text: string): void {
    scanning = false;
    if (!isPairingCode(text)) {
      codeError = t.scan.notOpendocx;
      void focusLater('[data-pair="scan"]');
      return;
    }
    code = text.trim();
    codeError = null;
    announce(t.scan.read, "ok");
    void focusLater('[data-pair="submit"]');
  }

  function scanStopped(problem: CameraProblem | null): void {
    scanning = false;
    if (problem) codeError = t.scan.problems[problem] ?? t.scan.problems.failed ?? null;
    void focusLater(problem ? '[name="pair_code"]' : '[data-pair="scan"]');
  }

  const readAlert = (alert: SyncAlert) =>
    work(async () => {
      await markAlertRead(alert.id);
      alerts = alerts.filter((a) => a.id !== alert.id);
    });

  const bring = () =>
    work(async () => {
      const move = await bringTalonario();
      talon = move.talonario;
      if (move.result === "received" || move.result === "already_holder") announce(tt.received, "ok");
      else if (move.result === "waiting") announce(fill(tt.waiting, { nombre: holderName }), "ok");
      else announce(tt.refused, "error");
    });

  const cancel = () =>
    work(async () => {
      talon = await cancelTalonarioRequest();
    });

  function openRecover(): void {
    recoverText = "";
    recoverError = null;
    preview = null;
    recoverOpen = true;
    recoveryPreview()
      .then((p) => (preview = p))
      .catch(() => {});
  }

  const recover = () => {
    if (recoverText.trim().toUpperCase() !== RECOVERY_WORD) {
      recoverError = tt.recoverWrong;
      return;
    }
    return work(async () => {
      talon = await recoverTalonario(recoverText.trim());
      recoverOpen = false;
      announce(tt.recovered, "ok");
      await load();
    });
  };
</script>

<div class="card">
  <h3>{t.title}</h3>
  <p>{t.help}</p>

  {#if alerts.length > 0}
    <section class="alerts" aria-labelledby="sync-alerts-title">
      <h4 id="sync-alerts-title"><Icon name="warn" /> {t.alertsTitle}</h4>
      <p>{blocking ? t.alertsBlocking : t.alertsHelp}</p>
      <ul>
        {#each alerts as alert (alert.id)}
          <li>
            <p class="muted">{fill(t.alertFrom, { nombre: alert.device_name ?? t.unknownDevice, fecha: when(alert.at) })}</p>
            <p>
              {t.alertReasons[alert.reason] ?? t.alertOther}
              {#if alert.display_number}{fill(t.alertNumber, { numero: alert.display_number })}{/if}
            </p>
            <Button {busy} onclick={() => readAlert(alert)}>{t.alertRead}</Button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <p>{status?.last_sync_at ? fill(t.last, { fecha: when(status.last_sync_at) }) : t.never}</p>
  {#if status?.listen_error}
    <p class="problem" role="alert">{errorMessage({ code: status.listen_error })}</p>
  {/if}

  <div class="actions">
    {#if devices.length > 0}
      <Button variant="primary" busy={syncing} onclick={sync}>{t.syncNow}</Button>
    {/if}
    {#if phone}
      <Button onclick={() => ((phoneOpen = true), (codeError = null))}>{t.pairPhone}</Button>
    {:else}
      <Button onclick={() => (pairOpen = true)}>{t.pair}</Button>
    {/if}
  </div>
  {#if results.length > 0}
    <ul class="results">
      {#each results as peer (peer.device_id)}<li>{outcome(peer)}</li>{/each}
    </ul>
  {/if}
  {#if !phone}<p class="muted">{t.firewall}</p>{/if}

  <h4>{t.devicesTitle}</h4>
  {#if devices.length === 0}
    <p class="muted">{t.nothingToSync}</p>
  {:else}
    <ul class="devices">
      {#each devices as device (device.device_id)}
        <li>
          <p>
            <strong>{device.name}</strong> · {device.listens ? t.computer : t.phone}
            {#if device.holds_talonario}· <span aria-hidden="true">📒</span> {t.holdsTalonario}{/if}
          </p>
          {#if device.replaced_by}
            <p class="replaced"><Icon name="warn" /> {fill(t.replaced, { nombre: device.replaced_by })}</p>
          {:else}
            <p class="muted">
              {device.last_sync_at ? fill(t.lastSync, { fecha: when(device.last_sync_at) }) : t.neverSynced}
              {#if device.last_error}· {errorMessage({ code: device.last_error })}{/if}
            </p>
          {/if}
          <Button {busy} aria-label={`${t.unlink} «${device.name}»`} onclick={() => askUnlink(device)}>{t.unlink}</Button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if talon}
    <h4>{tt.title}</h4>
    <p class="muted">{tt.help}</p>
    <p>
      <strong>
        {talon.is_this_device ? tt.here : talon.holder_device_id ? fill(tt.there, { nombre: holderName }) : tt.none}
      </strong>
    </p>
    {#if !talon.is_this_device && talon.holder_device_id}
      {#if !talon.holder_linked}
        <p>{tt.notLinked}</p>
      {:else if talon.request_pending}
        <p role="status">{fill(tt.waiting, { nombre: holderName })}</p>
        <Button {busy} onclick={cancel}>{tt.cancel}</Button>
      {:else}
        <Button variant="primary" {busy} onclick={bring}>{tt.bring}</Button>
      {/if}
      <p class="muted recover-help">{tt.recoverHelp}</p>
      <Button variant="danger" onclick={openRecover}>{tt.recover}</Button>
    {/if}
  {/if}
</div>

{#if !phone}
  <PairDialog bind:open={pairOpen} onpaired={() => void load()} />
{/if}

<Dialog bind:open={phoneOpen} title={t.pairPhone} onclose={() => (scanning = false)}>
  <form id="pair-phone-form" onsubmit={pairPhone} novalidate>
    <p>{t.pairPhoneHelp}</p>
    {#if camera}
      {#if scanning}
        <QrScanner onresult={scanned} onstop={scanStopped} />
      {:else}
        <p class="muted">{t.scan.help}</p>
        <p><Button data-pair="scan" onclick={startScan}>{t.scan.start}</Button></p>
      {/if}
    {/if}
    <Field label={t.codeField} name="pair_code" multiline required error={codeError} bind:value={code} />
    <Field label={t.deviceName} name="device_name" bind:value={deviceName} />
  </form>
  {#snippet actions()}
    <Button type="submit" form="pair-phone-form" variant="primary" data-pair="submit" {busy}>{t.pairPhoneButton}</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={unlinkOpen} title={fill(t.unlinkTitle, { nombre: unlinking?.name ?? "" })}>
  <p>{t.unlinkText}</p>
  {#snippet actions()}
    <Button variant="danger" {busy} onclick={unlink}>{t.unlinkYes}</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={recoverOpen} title={tt.recoverTitle}>
  <p>{fill(tt.recoverText, { nombre: holderName })}</p>
  {#if preview}
    <p><strong>{fill(tt.recoverSeries, { primera: preview.first, segunda: preview.second })}</strong></p>
  {/if}
  <Field label={tt.recoverLabel} name="recover_confirm" autocomplete="off" error={recoverError} bind:value={recoverText} />
  {#snippet actions()}
    <Button variant="danger" {busy} onclick={recover}>{tt.recover}</Button>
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
  ul {
    list-style: none;
    padding: 0;
    margin: 0 0 var(--space-3);
  }
  .devices li,
  .alerts li {
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .devices p,
  .alerts p {
    margin-bottom: var(--space-1);
  }
  .alerts {
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--warn);
    margin-bottom: var(--space-3);
  }
  .alerts h4 {
    margin-top: 0;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  .results li {
    padding: var(--space-1) 0;
  }
  .problem {
    font-weight: 600;
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--danger);
  }
  .recover-help {
    margin-top: var(--space-3);
  }
  .replaced {
    font-weight: 600;
  }
</style>
