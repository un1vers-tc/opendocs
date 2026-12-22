<script lang="ts" generics="T extends string">
  /**
   * Accessible tab list (WAI-ARIA tabs pattern, automatic activation).
   * The panels live in the parent: `<div role="tabpanel" id="panel-{id}"
   * aria-labelledby="tab-{id}">`.
   */
  interface Tab {
    id: T;
    label: string;
    /** The start of `label`, all that narrow screens show (screen readers get it whole). */
    short?: string;
  }

  interface Props {
    tabs: readonly Tab[];
    selected: T;
    /** Accessible name of the tab list. */
    label: string;
  }

  let { tabs, selected = $bindable(), label }: Props = $props();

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
        next = index === last ? 0 : index + 1;
        break;
      case "ArrowLeft":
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

<div class="tabs" role="tablist" aria-label={label}>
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
      {#if tab.short}{tab.short} <span class="rest">{tab.label.slice(tab.short.length).trim()}</span>{:else}{tab.label}{/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  .tab {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 0;
    /* The selected tab is marked by a thick bar and bold text, not by colour alone. */
    border-bottom: 4px solid transparent;
    border-radius: var(--radius) var(--radius) 0 0;
    background: transparent;
    color: var(--text);
    font-size: 1.0625rem;
    cursor: pointer;
  }

  .tab:hover {
    background: var(--surface-2);
  }

  .tab[aria-selected="true"] {
    border-bottom-color: var(--primary);
    color: var(--primary-text);
    font-weight: 700;
  }

  /* Phone: the three tabs fit in one row. */
  @media (max-width: 40rem) {
    .tab {
      padding-inline: var(--space-2);
    }
    .rest {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
</style>
