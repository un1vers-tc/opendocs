<!-- The drawing of a kind of document (decoration: its name is always next to it). -->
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

<span class="mark" class:big aria-hidden="true"><Icon name={kindIcon[kind]} size={big ? 1.75 : 1.375} /></span>

<style>
  .mark {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    border-radius: 50%;
    background: var(--surface-2);
    color: var(--primary-text);
    font-size: 1rem;
  }
  .big {
    width: 3.5rem;
    height: 3.5rem;
  }
</style>
