<!--
  Home of "Facturas y albaranes". "Nueva factura" comes first and is the
  largest button; the other actions follow, then the latest documents.
-->
<script lang="ts" module>
  export type HomeTarget = "clients" | "catalogue" | "documents" | "templates";
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { listDocuments } from "../../lib/api/facturas";
  import type { DocKind, DocumentSummary } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import DocumentTable from "./DocumentTable.svelte";

  interface Props {
    oncreate: (kind: DocKind) => void;
    onopen: (id: string) => void;
    onnavigate: (target: HomeTarget) => void;
  }

  let { oncreate, onopen, onnavigate }: Props = $props();
  const f = es.facturas;
  const RECENT = 5;
  let recent = $state<DocumentSummary[]>([]);

  onMount(async () => {
    try {
      recent = (await listDocuments()).slice(0, RECENT);
    } catch {
      recent = []; // Outside the installed app: nothing to list.
    }
  });
</script>

<section aria-labelledby="facturas-title">
  <h2 id="facturas-title" tabindex="-1">{f.title}</h2>

  <div class="main-action">
    <button type="button" class="btn btn-primary btn-big new" onclick={() => oncreate("factura")}>
      <svg viewBox="0 0 24 24" width="32" height="32" aria-hidden="true" focusable="false">
        <path d="M12 4v16M4 12h16" stroke="currentColor" stroke-width="3" stroke-linecap="round" />
      </svg>
      {f.newInvoice}
    </button>
  </div>

  <ul class="actions">
    <li>
      <button type="button" class="btn" onclick={() => oncreate("presupuesto")}>{f.newQuote}</button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => oncreate("albaran")}>{f.newDeliveryNote}</button>
    </li>
    <li><button type="button" class="btn" onclick={() => onnavigate("clients")}>{f.clients}</button></li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("catalogue")}>{f.catalogue}</button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("documents")}>
        {f.allDocuments}
      </button>
    </li>
    <li>
      <button type="button" class="btn" onclick={() => onnavigate("templates")}>{f.templates}</button>
    </li>
  </ul>

  <p class="muted">{f.intro}</p>

  <h3>{f.recent}</h3>
  <DocumentTable caption={f.recent} hideCaption rows={recent} {onopen} empty={f.noDocuments} />
</section>

<style>
  .main-action {
    margin-bottom: var(--space-4);
  }
  .new {
    font-size: 1.625rem;
    min-height: 5rem;
    padding: var(--space-3) var(--space-5);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0 0 var(--space-4);
    padding: 0;
    list-style: none;
  }
  .actions .btn {
    min-height: 3.5rem;
    font-size: 1.125rem;
  }
</style>
