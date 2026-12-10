<script lang="ts">
  import { es } from "../i18n/es";
  import { dismiss, getToasts } from "./toast.svelte";

  const icons = { info: "ℹ️", ok: "✅", error: "⚠️" } as const;
</script>

<!-- The live region is always in the DOM so that new messages are announced. -->
<div class="toaster" role="status" aria-live="polite" aria-label={es.a11y.notifications}>
  {#each getToasts() as toast (toast.id)}
    <div class="toast toast-{toast.kind}">
      <span aria-hidden="true">{icons[toast.kind]}</span>
      <span class="toast-text">{toast.text}</span>
      <button type="button" class="toast-close" onclick={() => dismiss(toast.id)}>
        <span aria-hidden="true">✕</span>
        <span class="sr-only">{es.a11y.close}</span>
      </button>
    </div>
  {/each}
</div>

<style>
  .toaster {
    position: fixed;
    inset-inline: var(--space-3);
    bottom: var(--space-3);
    z-index: 50;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: min(40rem, 100%);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
    background: var(--surface-2);
    color: var(--text);
    border: 2px solid var(--border);
    border-radius: var(--radius);
    font-weight: 600;
  }

  .toast-error {
    border-color: var(--danger);
  }

  .toast-ok {
    border-color: var(--ok);
  }

  .toast-close {
    min-width: var(--target);
    min-height: var(--target);
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    cursor: pointer;
  }

  .toast-close:hover {
    background: var(--surface);
  }
</style>
