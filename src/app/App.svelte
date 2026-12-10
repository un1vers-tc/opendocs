<script lang="ts">
  import { es } from "../lib/i18n/es";
  import Tabs from "../lib/ui/Tabs.svelte";
  import ThemeToggle from "../lib/ui/ThemeToggle.svelte";
  import Toaster from "../lib/ui/Toaster.svelte";
  import FacturasHome from "../features/facturas/FacturasHome.svelte";
  import EditorHome from "../features/editor/EditorHome.svelte";
  import Ajustes from "../features/ajustes/Ajustes.svelte";

  type TabId = "facturas" | "editor" | "ajustes";

  const tabs: readonly { id: TabId; label: string }[] = [
    { id: "facturas", label: es.tabs.facturas },
    { id: "editor", label: es.tabs.editor },
    { id: "ajustes", label: es.tabs.ajustes },
  ];

  let selected = $state<TabId>("facturas");
</script>

<a class="skip-link" href="#contenido">{es.a11y.skipToContent}</a>

<header class="app-header">
  <h1 class="app-name">{es.app.name}</h1>
  <Tabs {tabs} bind:selected label={es.tabs.label} />
  <div class="header-tools"><ThemeToggle /></div>
</header>

<main id="contenido" tabindex="-1">
  {#each tabs as tab (tab.id)}
    <div
      role="tabpanel"
      id="panel-{tab.id}"
      aria-labelledby="tab-{tab.id}"
      hidden={selected !== tab.id}
    >
      {#if selected === tab.id}
        {#if tab.id === "facturas"}
          <FacturasHome />
        {:else if tab.id === "editor"}
          <EditorHome />
        {:else}
          <Ajustes />
        {/if}
      {/if}
    </div>
  {/each}
</main>

<Toaster />

<style>
  .app-header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-2) var(--space-3) 0;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }

  .app-name {
    margin: 0;
    padding-bottom: var(--space-2);
    font-size: 1.25rem;
    color: var(--primary-text);
  }

  .header-tools {
    margin-inline-start: auto;
    padding-bottom: var(--space-2);
  }

  main {
    max-width: 72rem;
    margin: 0 auto;
    padding: var(--space-4) var(--space-3) 6rem;
  }

  main:focus {
    outline: none;
  }
</style>
