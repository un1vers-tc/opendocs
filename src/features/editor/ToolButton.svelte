<!--
  Ribbon button: a symbol and its visible name (the name is also the tooltip,
  with the shortcut). Part of a roving-tabindex toolbar (see roving.ts).
-->
<script lang="ts">
  interface Props {
    label: string;
    /** Symbol shown above the name; hidden from screen readers. */
    glyph: string;
    /** Tooltip, e.g. "Negrita (Ctrl+B)". */
    title?: string;
    /** For on/off buttons (bold…); leave out for plain actions. */
    pressed?: boolean;
    disabled?: boolean;
    glyphClass?: string;
    onclick: () => void;
  }

  let { label, glyph, title, pressed, disabled = false, glyphClass = "", onclick }: Props = $props();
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
  <span class="glyph {glyphClass}" aria-hidden="true">{glyph}</span>
  <span class="name">{label}</span>
</button>

<style>
  .tool {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.125rem;
    min-width: 3.25rem;
    min-height: 3rem;
    padding: var(--space-1) var(--space-2);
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
  .glyph {
    font-size: 1.125rem;
    line-height: 1.25;
    min-height: 1.4rem;
  }
  .name {
    font-size: 0.8125rem;
    line-height: 1.2;
    white-space: nowrap;
  }
  :global(.glyph-u) {
    text-decoration: underline;
  }
  :global(.glyph-i) {
    font-style: italic;
  }
  :global(.glyph-b) {
    font-weight: 700;
  }
</style>
