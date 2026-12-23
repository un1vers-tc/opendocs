<!-- The colour and drawing of a kind of document (decoration: its name is always next to it). -->
<script lang="ts" module>
  import type { DocKind } from "../../lib/api/types";
  import type { IconName } from "../../lib/ui/Icon.svelte";

  export const kindIcon: Record<DocKind, IconName> = {
    factura: "invoice",
    presupuesto: "quote",
    albaran: "note",
    rectificativa: "undo",
  };
</script>

<script lang="ts">
  import Icon from "../../lib/ui/Icon.svelte";

  let { kind, big = false }: { kind: DocKind; big?: boolean } = $props();
</script>

<span class="mark {kind}" class:big aria-hidden="true"><Icon name={kindIcon[kind]} size={big ? 1.75 : 1.125} /></span>

<style>
  .mark {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 2.25rem;
    height: 2.25rem;
    border-radius: var(--radius-sheet);
    background: var(--surface-2);
    color: var(--primary-text);
  }
  .big {
    width: 3rem;
    height: 3rem;
  }
  .presupuesto {
    background: var(--quote-bg);
    color: var(--quote);
  }
  .albaran {
    background: var(--note-bg);
    color: var(--note);
  }
  .rectificativa {
    background: var(--corrective-bg);
    color: var(--corrective);
  }
</style>
