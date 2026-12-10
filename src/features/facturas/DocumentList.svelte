<!-- Every document, newest first. Filters, archive and payments come in task 1.14. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { listDocuments } from "../../lib/api/facturas";
  import type { DocumentSummary } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { announce } from "../../lib/ui/toast.svelte";
  import DocumentTable from "./DocumentTable.svelte";

  let { onopen }: { onopen: (id: string) => void } = $props();
  const f = es.facturas;
  let rows = $state<DocumentSummary[]>([]);

  onMount(async () => {
    try {
      rows = await listDocuments();
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  });
</script>

<h2 tabindex="-1">{f.allDocuments}</h2>
<DocumentTable caption={f.allDocuments} hideCaption {rows} {onopen} empty={f.noDocuments} />
