<script lang="ts" generics="T extends string">
  import Icon, { type IconName } from "./Icon.svelte";

  /**
   * The sections of the app: a column at the side, or a row at the bottom of a
   * phone (App.svelte places it). Accessible tab list (WAI-ARIA tabs pattern, automatic activation).
   * The panels live in the parent: `<div role="tabpanel" id="panel-{id}"
   * aria-labelledby="tab-{id}">`.
   */
  interface Tab {
    id: T;
    label: string;
    /** The start of `label`, all that is seen (screen readers get it whole). */
    short?: string;
    icon?: IconName;
  }

  interface Props {
    tabs: readonly Tab[];
    selected: T;
    /** Accessible name of the tab list. */
    label: string;
    /** One above the other (said to screen readers; all four arrows always work). */
    vertical?: boolean;
    /** Inside a screen instead of the main sections. */
    inline?: boolean;
  }

  let { tabs, selected = $bindable(), label, vertical = false, inline = false }: Props = $props();

  const buttons: HTMLButtonElement[] = $state([]);

  function select(index: number): void {
    const tab = tabs[index];
    if (!tab) return;
    selected = tab.id;
    buttons[index]?.focus();
  }

  function onKeydown(event: KeyboardEvent, index: number): void {
    const last = tabs.length - 1;
    let next: number;
    switch (event.key) {
      case "ArrowRight":
      case "ArrowDown":
        next = index === last ? 0 : index + 1;
        break;
      case "ArrowLeft":
      case "ArrowUp":
        next = index === 0 ? last : index - 1;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = last;
        break;
      default:
        return;
    }
    event.preventDefault();
    select(next);
  }
</script>

<div class="tabs" class:inline role="tablist" aria-label={label} aria-orientation={vertical ? "vertical" : undefined}>
  {#each tabs as tab, index (tab.id)}
    <button
      bind:this={buttons[index]}
      type="button"
      role="tab"
      id="tab-{tab.id}"
      class="tab"
      aria-selected={selected === tab.id}
      aria-controls="panel-{tab.id}"
      tabindex={selected === tab.id ? 0 : -1}
      onclick={() => select(index)}
      onkeydown={(event) => onKeydown(event, index)}
    >
      {#if tab.icon}<span class="drawing"><Icon name={tab.icon} size={1.625} /></span>{/if}
      <span class="words">{#if tab.short}{tab.short} <span class="rest">{tab.label.slice(tab.short.length).trim()}</span>{:else}{tab.label}{/if}</span>
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .tab {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    min-width: 0;
    padding: var(--space-2) 0.125rem 0.375rem;
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: none;
    color: var(--text-muted);
    font-size: 0.9375rem;
    font-weight: 600;
    line-height: 1.2;
    text-align: center;
    cursor: pointer;
  }

  .drawing {
    display: grid;
    place-items: center;
    width: 4rem;
    max-width: 100%;
    height: 2.25rem;
    border-radius: 1.125rem;
    transition: background-color 150ms ease-out;
  }

  .tab:hover .drawing {
    background: var(--surface-2);
  }

  /* The open section: its drawing on a filled pill and bolder words, not only a colour. */
  .tab[aria-selected="true"] {
    color: var(--primary-text);
    font-weight: 800;
  }

  .tab[aria-selected="true"] .drawing {
    background: var(--primary);
    color: var(--on-primary);
  }

  .rest {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* Phone: a row at the bottom, where the thumb is. */
  @media (max-width: 40rem) {
    .tabs {
      flex-direction: row;
      gap: 0;
    }
    .tab {
      flex: 1 1 0;
      font-size: 0.875rem;
    }
  }

  /* Inside a screen (the ribbon of the document editor): words only, in a row. */
  .inline {
    flex-flow: row wrap;
    gap: var(--space-1);
  }
  .inline .tab {
    flex: none;
    justify-content: center;
    min-height: var(--target);
    padding: var(--space-1) var(--space-3);
    font-size: 1rem;
  }
  .inline .tab:hover {
    background: var(--surface-2);
  }
  .inline .tab[aria-selected="true"] {
    box-shadow: inset 0 -0.1875rem 0 var(--primary);
    border-radius: var(--radius) var(--radius) 0 0;
  }
  @media (max-width: 40rem) {
    .inline .tab {
      padding-inline: var(--space-2);
    }
  }
</style>
