<!--
  Ribbon button: a symbol and its visible name (the name is also the tooltip,
  with the shortcut). Part of a roving-tabindex toolbar (see roving.ts).
-->
<script lang="ts">
  import ToolIcon, { type ToolIconName } from "./ToolIcon.svelte";

  interface Props {
    label: string;
    /** Drawing shown above the name; hidden from screen readers. */
    icon: ToolIconName;
    /** Tooltip, e.g. "Negrita (Ctrl+B)". */
    title?: string;
    /** For on/off buttons (bold…); leave out for plain actions. */
    pressed?: boolean;
    disabled?: boolean;
    onclick: () => void;
  }

  let { label, icon, title, pressed, disabled = false, onclick }: Props = $props();
</script>

<button
  type="button"
  class="tool"
  data-roving
  title={title ?? label}
  aria-pressed={pressed}
  {disabled}
  {onclick}
>
  <ToolIcon name={icon} />
  <span class="name">{label}</span>
</button>

<style>
  .tool {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.25rem;
    min-width: 3.5rem;
    min-height: 3.5rem;
    padding: var(--space-1) 0.375rem;
    border: 2px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text);
    cursor: pointer;
  }
  .tool:hover:not(:disabled) {
    background: var(--surface-2);
  }
  /* Pressed is shown with a border and a filled background, not by colour alone. */
  .tool[aria-pressed="true"] {
    border-color: var(--primary-text);
    background: var(--surface-2);
    font-weight: 700;
  }
  .tool:disabled {
    color: var(--text-muted);
    cursor: default;
    opacity: 0.8;
  }
  .name {
    font-size: 0.8125rem;
    line-height: 1.2;
    white-space: nowrap;
  }
</style>
