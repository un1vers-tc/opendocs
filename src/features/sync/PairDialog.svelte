<!--
  «Vincular móvil» (computer): shows a QR and the same code as text, waits for
  the phone, and asks «¿Vincular «…»?» before anything is shared.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import {
    answerPairing,
    pairingStatus,
    startPairing,
    stopPairing,
    type PairingInfo,
    type PairingStatus,
  } from "../../lib/api/sync";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { focusLater } from "../../lib/ui/focusLater";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    open: boolean;
    /** A device was linked. */
    onpaired?: () => void;
    /** How often the dialog asks for news (ms). */
    pollEvery?: number;
  }

  let { open = $bindable(false), onpaired, pollEvery = 1000 }: Props = $props();

  const t = es.sync;
  const fill = (text: string, values: Record<string, string>) =>
    text.replace(/\{(\w+)\}/g, (_, key: string) => values[key] ?? "");

  let info = $state<PairingInfo | null>(null);
  let status = $state<PairingStatus | null>(null);
  let failure = $state<string | null>(null);
  let busy = $state(false);
  let timer: ReturnType<typeof setInterval> | undefined;

  const qr = $derived(info ? `data:image/svg+xml;utf8,${encodeURIComponent(info.qr_svg)}` : "");
  const expiresAt = $derived(
    info ? new Date(info.expires_at).toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" }) : "",
  );
  const phase = $derived(status?.phase ?? "waiting");
  /** One short polite line per phase change (REVIEW-phase3 L9): the dialog body is not a live region. */
  const spoken = $derived.by(() => {
    if (failure) return failure;
    if (phase === "confirm" && status?.device) return fill(t.confirm, { nombre: status.device.name });
    if (phase === "paired") return fill(t.paired, { nombre: status?.device?.name ?? "" });
    if (phase === "expired") return t.expired;
    if (phase === "failed") return errorMessage({ code: status?.error ?? "unknown" });
    return "";
  });

  async function begin(): Promise<void> {
    failure = null;
    status = null;
    info = null;
    try {
      info = await startPairing();
      watch();
    } catch (error) {
      failure = errorMessage(error);
    }
  }

  function watch(): void {
    clearInterval(timer);
    timer = setInterval(() => void poll(), pollEvery);
  }

  async function poll(): Promise<void> {
    try {
      const next = await pairingStatus();
      const before = status?.phase;
      status = next;
      if (next.phase === before) return;
      if (next.phase === "confirm") void focusLater('[data-pair="question"]');
      if (next.phase === "paired") {
        clearInterval(timer);
        announce(fill(t.paired, { nombre: next.device?.name ?? "" }), "ok");
        onpaired?.();
      }
      if (next.phase === "expired" || next.phase === "failed") clearInterval(timer);
    } catch {
      // A missed answer is retried on the next tick.
    }
  }

  async function answer(accept: boolean): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      status = await answerPairing(accept);
      if (!accept) open = false;
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  async function copy(): Promise<void> {
    if (!info) return;
    try {
      await navigator.clipboard.writeText(info.code);
      announce(t.copied, "ok");
    } catch {
      // No clipboard: select the text so it can be copied by hand.
      const box = document.querySelector<HTMLTextAreaElement>('[data-pair="code"]');
      box?.select();
    }
  }

  function close(): void {
    clearInterval(timer);
    info = null;
    status = null;
    void stopPairing().catch(() => {});
  }

  $effect(() => {
    if (open) void begin();
  });

  onDestroy(() => {
    if (timer !== undefined) close();
  });
</script>

<Dialog bind:open title={t.pairTitle} onclose={close}>
  <p class="sr-only" role="status">{spoken}</p>
  <div>
    {#if failure}
      <p class="problem">{failure}</p>
    {:else if phase === "confirm" && status?.device}
      <p class="question" data-pair="question" tabindex="-1">
        <strong>{fill(t.confirm, { nombre: status.device.name })}</strong>
      </p>
      <p>{t.confirmHelp}</p>
    {:else if phase === "paired"}
      <p><strong>{fill(t.paired, { nombre: status?.device?.name ?? "" })}</strong></p>
    {:else if phase === "expired"}
      <p class="problem">{t.expired}</p>
    {:else if phase === "failed"}
      <p class="problem">{errorMessage({ code: status?.error ?? "unknown" })}</p>
    {:else if info}
      <ol>
        {#each t.pairSteps as step (step)}<li>{step}</li>{/each}
      </ol>
      <img class="qr" src={qr} alt={t.qrAlt} width="240" height="240" />
      <label class="code-label" for="pair-code">{t.codeLabel}</label>
      <textarea id="pair-code" data-pair="code" readonly rows="3">{info.code}</textarea>
      <Button onclick={copy}>{t.copy}</Button>
      <p class="muted">{fill(t.expires, { hora: expiresAt })} {t.waiting}</p>
    {/if}
  </div>
  {#snippet actions()}
    {#if phase === "confirm"}
      <Button variant="primary" {busy} onclick={() => answer(true)}>{t.yes}</Button>
      <Button {busy} onclick={() => answer(false)}>{t.no}</Button>
    {:else if failure || phase === "expired" || phase === "failed"}
      <Button variant="primary" onclick={begin}>{t.newCode}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  ol {
    padding-inline-start: 1.5rem;
  }
  .qr {
    display: block;
    width: 15rem;
    height: 15rem;
    max-width: 100%;
    margin: var(--space-3) 0;
    background: #fff;
    padding: var(--space-2);
    border-radius: var(--radius);
  }
  .code-label {
    display: block;
    font-weight: 600;
    margin-bottom: var(--space-1);
  }
  textarea {
    width: 100%;
    font-family: monospace;
    font-size: 0.875rem;
    margin-bottom: var(--space-2);
  }
  .problem {
    font-weight: 600;
    padding: var(--space-2) var(--space-3);
    border-inline-start: 4px solid var(--danger);
  }
  .question {
    font-size: 1.25rem;
  }
</style>
