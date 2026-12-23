<script lang="ts">
  import { es } from "../i18n/es";
  import Icon from "./Icon.svelte";
  import { dismiss, getToasts, pause, resume } from "./toast.svelte";

  const icons = { info: "remind", ok: "ok", error: "warn" } as const;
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
      <span class="drawing"><Icon name={icons[toast.kind]} size={1.375} /></span>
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
  /* Computer: at the corner. Phone: at the top, like the messages of the phone itself. */
  .toaster {
    position: fixed;
    inset-inline-end: var(--space-4);
    bottom: var(--space-4);
    z-index: 50;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-2);
    width: min(27rem, calc(100vw - 2 * var(--space-3)));
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    width: 100%;
    padding: 0.75rem 0.5rem 0.75rem 0.75rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-sheet);
    background: var(--bg);
    color: var(--text);
    box-shadow: var(--shadow);
    font-weight: 600;
    line-height: 1.35;
    animation: arrive 260ms cubic-bezier(0.2, 0.9, 0.3, 1.15);
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(1.5rem) scale(0.97);
    }
  }

  .drawing {
    display: grid;
    flex: none;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    border-radius: 50%;
    background: var(--surface-2);
    color: var(--primary-text);
  }
  .toast-ok .drawing {
    background: var(--ok-bg);
    color: var(--ok);
  }
  .toast-error {
    border-color: var(--danger);
  }
  .toast-error .drawing {
    background: var(--danger-bg);
    color: var(--danger);
  }

  .toast-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .toast-close {
    display: grid;
    flex: none;
    place-items: center;
    min-width: var(--target);
    min-height: var(--target);
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
  }

  .toast-close:hover {
    background: var(--surface-2);
  }

  @media (max-width: 40rem) {
    .toaster {
      inset-inline: var(--space-2);
      top: calc(var(--space-2) + env(safe-area-inset-top, 0px));
      bottom: auto;
      width: auto;
    }
    @keyframes arrive {
      from {
        opacity: 0;
        transform: translateY(-1.5rem) scale(0.97);
      }
    }
  }
</style>
