<script lang="ts">
  import { es } from "../i18n/es";
  import Icon from "./Icon.svelte";
  import { dismiss, getToasts, pause, resume } from "./toast.svelte";

  const icons = { info: "go", ok: "ok", error: "warn" } as const;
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
      <Icon name={icons[toast.kind]} />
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
        <Icon name="close" />
      </button>
    </div>
  {/each}
</section>

<style>
  .toaster {
    position: fixed;
    inset-inline: var(--space-3);
    /* Clear of the phone's navigation bar when drawn edge to edge (0 on desktop). */
    bottom: calc(var(--space-3) + var(--bar) + env(safe-area-inset-bottom, 0px));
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
    background: var(--rail);
    color: var(--on-rail);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-weight: 600;
    --focus: var(--accent);
  }

  .toast :global(svg) {
    flex: none;
    color: var(--accent);
  }
  .toast .toast-close :global(svg) {
    color: inherit;
  }

  .toast-error {
    background: var(--danger-bg);
    color: var(--danger);
    border-color: var(--danger);
    --focus: var(--danger);
  }
  .toast-error :global(svg) {
    color: inherit;
  }

  .toast-close {
    min-width: var(--target);
    min-height: var(--target);
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: inherit;
    cursor: pointer;
  }

  .toast-close:hover {
    background: rgb(128 110 170 / 0.35);
  }
</style>
