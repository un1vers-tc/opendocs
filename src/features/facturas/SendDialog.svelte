<!--
  A ready-made text for the client: to send a document or to claim an unpaid
  invoice. The user can change it. opendocx sends nothing by itself: the
  buttons open WhatsApp or the e-mail program with the text written.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { errorMessage, toApiError } from "../../lib/api/errors";
  import { exportPdf } from "../../lib/api/facturas";
  import { fileNameOf, shareSavedFile, showSavedFile } from "../../lib/api/saved";
  import { documentMessage, openMessage, type Message, type Purpose } from "../../lib/api/tools";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    open: boolean;
    id: string;
    purpose: Purpose;
    phone: boolean;
  }

  let { open = $bindable(false), id, purpose, phone }: Props = $props();
  const t = es.facturas.send;
  /** The longest text the other programs take in one go (core `messages`). */
  const MAX = 1500;
  let message = $state<Message | null>(null);
  let body = $state("");
  let pdf = $state("");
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

  /** Writes the text again each time the dialog opens. */
  async function prepare(): Promise<void> {
    message = null;
    pdf = "";
    await run(async () => {
      message = await documentMessage(id, purpose);
      body = message.body;
      // On a computer the PDF has to be dragged into the message: have it ready.
      if (!phone) pdf = await exportPdf(id);
    });
  }

  $effect(() => {
    if (open) void untrack(prepare);
  });

  const whatsapp = () =>
    run(async () => {
      if (!message) return;
      try {
        await openMessage("whatsapp", message.phone, message.subject, body);
      } catch (error) {
        // The telephone saved is not one WhatsApp takes: the person is chosen there.
        if (toApiError(error).field !== "phone") throw error;
        await openMessage("whatsapp", "", message.subject, body);
      }
    });
  const email = () =>
    run(async () => {
      if (message) await openMessage("email", message.email, message.subject, body);
    });
  const share = () => run(async () => shareSavedFile(await exportPdf(id), body));
  const copy = () =>
    run(async () => {
      try {
        await navigator.clipboard.writeText(body);
        announce(t.copied, "ok");
      } catch {
        announce(t.copyFailed, "error");
      }
    });
</script>

<Dialog bind:open title={purpose === "reminder" ? t.reminderTitle : t.title}>
  <p>{purpose === "reminder" ? t.reminderIntro : t.intro}</p>
  <Field label={t.message} multiline maxlength={MAX} rows={9} bind:value={body} />
  {#if message}
    <ul class="to">
      <li>{message.phone ? t.toPhone.replace("{v}", message.phone) : t.noPhone}</li>
      <li>{message.email ? t.toEmail.replace("{v}", message.email) : t.noEmail}</li>
    </ul>
  {/if}
  {#if pdf}
    <p class="pdf">{t.drag.replace("{f}", fileNameOf(pdf))}</p>
    <Button {busy} onclick={() => run(() => showSavedFile(pdf))}>{t.showPdf}</Button>
  {/if}
  {#snippet actions()}
    {#if phone}
      <Button variant="primary" {busy} onclick={share}>{t.withPdf}</Button>
    {/if}
    <Button variant={phone ? "secondary" : "primary"} {busy} onclick={whatsapp}>{t.whatsapp}</Button>
    <Button {busy} onclick={email}>{t.email}</Button>
    <Button {busy} onclick={copy}>{t.copy}</Button>
  {/snippet}
</Dialog>

<style>
  .to {
    margin: 0 0 var(--space-3);
    padding-inline-start: var(--space-4);
    color: var(--text-muted);
  }
  .pdf {
    margin-bottom: var(--space-2);
    overflow-wrap: anywhere;
  }
</style>
