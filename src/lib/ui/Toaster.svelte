<script lang="ts">
  import { es } from "../i18n/es";
  import { dismiss, getToasts, pause, resume } from "./toast.svelte";

  const icons = { info: "ℹ️", ok: "✅", error: "⚠️" } as const;
</script>

<!--
  Live region with the text only, always in the DOM so new messages are
  announced. The visible list below carries the close buttons.
-->
<div class="sr-only" role="status" aria-live="polite">
  {#each getToasts() as toast (toast.id)}
    <p>{toast.text}</p>
  {/each}
</div>

<section
  class="toaster"
  aria-label={es.a11y.notifications}
  onpointerenter={pause}
  onpointerleave={resume}
  onfocusin={pause}
  onfocusout={resume}
>
  {#each getToasts() as toast (toast.id)}
    <div class="toast toast-{toast.kind}">
      <span aria-hidden="true">{icons[toast.kind]}</span>
      <span class="toast-text" aria-hidden="true">{toast.text}</span>
      <button
        type="button"
        class="toast-close"
        aria-label="{es.a11y.close}: {toast.text}"
        onclick={() => dismiss(toast.id)}
        onkeydown={(event) => {
          if (event.key === "Escape") dismiss(toast.id);
        }}
      >
        <span aria-hidden="true">✕</span>
      </button>
    </div>
  {/each}
</section>

<style>
  .toaster {
    position: fixed;
    inset-inline: var(--space-3);
    /* Clear of the phone's navigation bar when drawn edge to edge (0 on desktop). */
    bottom: calc(var(--space-3) + env(safe-area-inset-bottom, 0px));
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
