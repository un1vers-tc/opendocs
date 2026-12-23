<!--
  Root of "Facturas y albaranes". Shows the first-run wizard until the
  contractor's details exist, then the home screen and the screens it opens.
  When the screen changes, focus goes to its heading so screen-reader users
  know where they are (WCAG 2.4.3).
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { createDocument, setupStatus } from "../../lib/api/facturas";
  import type { DocKind } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { takeWantedDocument } from "../../lib/navigate.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import CatalogueList from "./CatalogueList.svelte";
  import ClientList from "./ClientList.svelte";
  import DocumentList from "./DocumentList.svelte";
  import DocumentScreen from "./DocumentScreen.svelte";
  import FacturasHome, { type HomeTarget } from "./FacturasHome.svelte";
  import NotesToInvoice from "./NotesToInvoice.svelte";
  import SetupWizard from "./SetupWizard.svelte";
  import TemplateList from "./TemplateList.svelte";

  type View =
    | { name: "loading" }
    | { name: "setup" }
    | { name: "home" }
    | { name: "clients" | "catalogue" | "templates" | "notes" }
    | { name: "documents"; show?: "pending" | "overdue" }
    | { name: "document"; id: string };

  const f = es.facturas;
  let view = $state<View>({ name: "loading" });
  let root: HTMLElement | undefined = $state();

  onMount(async () => {
    const wanted = takeWantedDocument();
    if (wanted) {
      await go({ name: "document", id: wanted });
      return;
    }
    try {
      const status = await setupStatus();
      view = { name: status.installed && status.has_issuer ? "home" : "setup" };
    } catch {
      // Outside the installed app (browser preview): nothing can be saved.
      view = { name: "home" };
    }
  });

  async function go(next: View): Promise<void> {
    view = next;
    await tick();
    root?.querySelector<HTMLElement>("h2")?.focus();
  }

  async function create(kind: DocKind): Promise<void> {
    try {
      const doc = await createDocument(kind);
      await go({ name: "document", id: doc.id });
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }

  const open = (id: string) => go({ name: "document", id });
  const home = () => go({ name: "home" });
</script>

<div bind:this={root} class="facturas">
  {#if view.name === "loading"}
    <p role="status">{f.loading}</p>
  {:else if view.name === "setup"}
    <SetupWizard ondone={home} />
  {:else if view.name === "home"}
    <FacturasHome
      oncreate={create}
      onopen={open}
      onnavigate={(name) => go({ name })}
      onmoney={(show) => go({ name: "documents", show })}
    />
  {:else}
    <nav aria-label={f.title}>
      <button type="button" class="btn back" onclick={home}>
        <Icon name="back" />
        {f.back}
      </button>
    </nav>
    {#if view.name === "documents"}
      {#key view.show}
        <DocumentList onopen={open} show={view.show} />
      {/key}
    {:else if view.name === "clients"}
      <ClientList />
    {:else if view.name === "catalogue"}
      <CatalogueList />
    {:else if view.name === "templates"}
      <TemplateList />
    {:else if view.name === "notes"}
      <NotesToInvoice onopen={open} />
    {:else if view.name === "document"}
      {#key view.id}
        <DocumentScreen id={view.id} onclose={home} onopen={open} onnotes={() => go({ name: "notes" })} />
      {/key}
    {/if}
  {/if}
</div>

<style>
  /* Larger text for a user who is not comfortable with computers. */
  .facturas {
    font-size: 1.125rem;
  }
  .back {
    margin-bottom: var(--space-3);
  }
</style>
