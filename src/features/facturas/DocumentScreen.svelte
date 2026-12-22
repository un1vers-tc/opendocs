<!--
  One document: the form while it is a draft (or while a finished quote or
  delivery note is being changed), the read-only view once it is issued.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { getDocument } from "../../lib/api/facturas";
  import type { Document } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { announce } from "../../lib/ui/toast.svelte";
  import DocumentForm from "./DocumentForm.svelte";
  import DocumentView from "./DocumentView.svelte";

  interface Props {
    id: string;
    onclose: () => void;
    onopen: (id: string) => void;
    /** Opens «Juntar albaranes». */
    onnotes?: () => void;
  }

  let { id, onclose, onopen, onnotes }: Props = $props();
  let doc = $state<Document | null>(null);
  let editing = $state(false);
  let box: HTMLElement | undefined = $state();

  onMount(async () => {
    try {
      doc = await getDocument(id);
      editing = doc.status === "borrador";
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  });

  async function show(next: Document, edit: boolean): Promise<void> {
    doc = next;
    editing = edit;
    await tick();
    box?.querySelector<HTMLElement>("h2")?.focus();
  }
</script>

<div bind:this={box}>
  {#if !doc}
    <h2 tabindex="-1">{es.facturas.loading}</h2>
  {:else if editing}
    <DocumentForm {id} {onclose} onissued={(issued) => show(issued, false)} />
  {:else}
    <DocumentView
      {doc}
      onchange={(changed) => (doc = changed)}
      {onopen}
      {onnotes}
      onedit={() => doc && show(doc, true)}
    />
  {/if}
</div>
