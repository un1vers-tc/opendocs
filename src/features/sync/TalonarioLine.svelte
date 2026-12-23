<!--
  Facturas home: who has the talonario (only once another device is linked)
  and a warning while sync alerts that block issuing wait to be read.
-->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { errorMessage } from "../../lib/api/errors";
  import { bringTalonario, syncStatus, talonario, SYNC_CHANGED, type SyncStatus, type Talonario } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.sync;
  const tt = es.sync.talonario;

  let status = $state<SyncStatus | null>(null);
  let talon = $state<Talonario | null>(null);
  let busy = $state(false);

  const name = $derived(talon?.holder_name ?? t.unknownDevice);
  const shown = $derived(!!talon?.holder_device_id && ((status?.devices ?? 0) > 0 || !talon.is_this_device));

  async function load(): Promise<void> {
    [status, talon] = await Promise.all([syncStatus().catch(() => null), talonario().catch(() => null)]);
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

  async function bring(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      const move = await bringTalonario();
      talon = move.talonario;
      if (move.result === "received" || move.result === "already_holder") announce(tt.received, "ok");
      else if (move.result === "waiting") announce(tt.waiting.replace("{nombre}", name), "ok");
      else announce(tt.refused, "error");
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

{#if (status?.blocking_alerts ?? 0) > 0}
  <p class="line warn" role="status">
    <Icon name="warn" /> {t.alertsTitle}: {t.alertsBlocking} ({es.tabs.ajustes} → {t.title})
  </p>
{/if}
{#if talon && shown}
  <div class="line">
    <p>
      <Icon name="pad" size={1.375} />
      {talon.is_this_device ? tt.here : tt.there.replace("{nombre}", name)}
    </p>
    {#if !talon.is_this_device}
      {#if !talon.holder_linked}
        <p>{tt.notLinked}</p>
      {:else if talon.request_pending}
        <p role="status">{tt.waiting.replace("{nombre}", name)}</p>
      {:else}
        <Button {busy} onclick={bring}>{tt.bring}</Button>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .line {
    margin: 0;
    padding: var(--space-2) 1.125rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--bg);
  }
  .line p {
    display: flex;
    align-items: center;
    gap: 0.875rem;
    margin: var(--space-2) 0;
    line-height: 1.35;
  }
  .line :global(svg) {
    flex: none;
    color: var(--primary-text);
  }
  .warn {
    padding-block: var(--space-3);
    background: var(--warn-bg);
    color: var(--warn);
    font-weight: 600;
  }
  .warn :global(svg) {
    color: inherit;
  }
</style>
