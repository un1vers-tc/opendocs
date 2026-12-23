<!--
  The issuer's logo: pick an image, it is redrawn as a small PNG, stored by
  hash and shown as a preview. The hash goes into `Issuer.logo_blob`.
-->
<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import { readBlob, storeLogo } from "../../lib/api/files";
  import { es } from "../../lib/i18n/es";
  import { resizeToPng } from "../../lib/image";
  import Icon from "../../lib/ui/Icon.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  let { hash = $bindable() }: { hash: string | null } = $props();
  const t = es.facturas.wizard;
  const uid = $props.id();

  let preview = $state<string | null>(null);
  let shown: string | null = null;
  let error = $state<string | null>(null);
  let busy = $state(false);
  let input: HTMLInputElement | undefined = $state();

  function show(bytes: Uint8Array, forHash: string): void {
    if (preview) URL.revokeObjectURL(preview);
    preview = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
    shown = forHash;
  }

  // Load the preview of a logo saved earlier (Ajustes).
  $effect(() => {
    const current = hash;
    if (!current || current === shown) return;
    readBlob(current)
      .then((bytes) => show(bytes, current))
      .catch(() => (preview = null));
  });

  $effect(() => () => {
    if (preview) URL.revokeObjectURL(preview);
  });

  async function pick(): Promise<void> {
    const file = input?.files?.[0];
    if (!file) return;
    busy = true;
    error = null;
    try {
      let bytes: Uint8Array;
      try {
        bytes = await resizeToPng(file);
      } catch {
        error = t.logoFailed;
        return;
      }
      const stored = await storeLogo(bytes);
      show(bytes, stored);
      hash = stored;
      announce(t.logoAdded, "ok");
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
      if (input) input.value = "";
    }
  }

  function remove(): void {
    if (preview) URL.revokeObjectURL(preview);
    preview = null;
    shown = null;
    hash = null;
    input?.focus();
  }
</script>

<div class="logo">
  <label for="{uid}-file">{t.logo}</label>
  <p id="{uid}-hint" class="hint">{t.logoHint}</p>
  <input
    bind:this={input}
    id="{uid}-file"
    name="logo"
    type="file"
    accept="image/png,image/jpeg"
    aria-describedby={error ? `${uid}-error ${uid}-hint` : `${uid}-hint`}
    aria-invalid={error ? true : undefined}
    aria-busy={busy || undefined}
    onchange={pick}
  />
  {#if error}
    <p id="{uid}-error" class="error">
      <Icon name="warn" />
      <span class="sr-only">{es.ui.errorPrefix}</span>
      {error}
    </p>
  {/if}
  {#if hash && preview}
    <img src={preview} alt={t.logoPreview} />
    <button type="button" class="btn" onclick={remove}>{t.removeLogo}</button>
  {/if}
</div>

<style>
  .logo {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    margin-bottom: var(--space-3);
  }
  label {
    font-weight: 600;
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
  }
  input {
    min-height: var(--target);
    max-width: 100%;
  }
  img {
    max-width: 18rem;
    max-height: 6rem;
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: #fff;
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }
</style>
