<!--
  Modal dialog on the native <dialog> element: the browser traps focus and
  closes it with Escape. Focus goes back to the element that opened it.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { es } from "../i18n/es";

  interface Props {
    open: boolean;
    title: string;
    children: Snippet;
    /** Buttons at the bottom (the close button is always there). */
    actions?: Snippet;
    onclose?: () => void;
    /** "alertdialog" for a question that interrupts the user (read out at once). */
    role?: "dialog" | "alertdialog";
    /** Id of the text that explains the dialog (read out when it opens). */
    describedby?: string;
    /** Name of the close button (default «Cerrar»). */
    closeLabel?: string;
  }

  let {
    open = $bindable(false),
    title,
    children,
    actions,
    onclose,
    role = "dialog",
    describedby,
    closeLabel = es.ui.closeDialog,
  }: Props = $props();

  const uid = $props.id();
  let dialog: HTMLDialogElement | undefined = $state();
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    } else if (!open && dialog.open) {
      if (typeof dialog.close === "function") dialog.close();
      else dialog.removeAttribute("open");
      finish();
    }
  });

  function finish(): void {
    opener?.focus();
    opener = null;
    onclose?.();
  }

  function cancel(event: Event): void {
    event.preventDefault();
    open = false;
  }
</script>

<dialog
  bind:this={dialog}
  role={role === "alertdialog" ? role : undefined}
  aria-labelledby="{uid}-title"
  aria-describedby={describedby}
  oncancel={cancel}
>
  <h2 id="{uid}-title">{title}</h2>
  <div class="body">{@render children()}</div>
  <div class="actions">
    {@render actions?.()}
    <button type="button" class="btn" onclick={() => (open = false)}>{closeLabel}</button>
  </div>
</dialog>

<style>
  dialog {
    max-width: min(40rem, calc(100vw - 2rem));
    width: 100%;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text);
    padding: var(--space-4);
    overflow-wrap: anywhere;
  }
  /* Phone or large text: a fixed small gutter so long words still fit (REVIEW-phase3 L16). */
  @media (max-width: 40rem) {
    dialog {
      max-width: calc(100vw - 16px);
      padding: var(--space-3);
    }
  }
  dialog::backdrop {
    background: rgb(27 12 58 / 0.6);
  }
  h2 {
    font-size: 1.5rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    justify-content: flex-end;
    margin-top: var(--space-4);
  }
</style>
