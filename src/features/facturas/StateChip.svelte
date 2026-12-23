<!-- State of a document: words, a drawing and a tint (never the colour alone). -->
<script lang="ts">
  import { todayIso } from "../../lib/dates";
  import Icon from "../../lib/ui/Icon.svelte";
  import { documentState, stateLook } from "./labels";

  let { doc }: { doc: Parameters<typeof documentState>[0] } = $props();
  const today = todayIso();
  const look = $derived(stateLook(doc, today));
</script>

<span class="chip {look.tone}">
  {#if look.icon}<Icon name={look.icon} size={1.125} />{/if}
  <span>{documentState(doc, today)}</span>
</span>

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.375em;
    padding: 0.1875rem 0.625rem;
    border: 1px solid transparent;
    border-radius: 1.5em;
    background: var(--surface-2);
    color: var(--text);
    font-size: 1rem;
    font-weight: 600;
    line-height: 1.3;
  }
  .chip :global(svg) {
    flex: none;
  }
  .wait,
  .late {
    background: var(--warn-bg);
    color: var(--warn);
  }
  .late {
    font-weight: 800;
  }
  .paid {
    background: var(--ok-bg);
    color: var(--ok);
  }
  /* A draft is not a finished sheet yet: dashed and empty. */
  .draft {
    border: 1px dashed var(--border);
    background: transparent;
    color: var(--text-muted);
  }
</style>
