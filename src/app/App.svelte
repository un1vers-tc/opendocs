<script lang="ts">
  import { wantedDocument } from "../lib/navigate.svelte";
  import { es } from "../lib/i18n/es";
  import Tabs from "../lib/ui/Tabs.svelte";
  import ThemeToggle from "../lib/ui/ThemeToggle.svelte";
  import Toaster from "../lib/ui/Toaster.svelte";
  import Facturas from "../features/facturas/Facturas.svelte";
  import EditorHome from "../features/editor/EditorHome.svelte";
  import Ajustes from "../features/ajustes/Ajustes.svelte";
  import { appLock, lockApp, loadLock } from "../lib/lock.svelte";
  import LockScreen from "./LockScreen.svelte";

  type TabId = "facturas" | "editor" | "ajustes";

  const tabs: readonly { id: TabId; label: string; short?: string }[] = [
    { id: "facturas", label: es.tabs.facturas, short: es.tabs.facturasShort },
    { id: "editor", label: es.tabs.editor },
    { id: "ajustes", label: es.tabs.ajustes },
  ];

  let selected = $state<TabId>("facturas");

  $effect(() => {
    void loadLock();
  });

  // Another section asked for a document (a list of the spreadsheet made into a quote).
  $effect(() => {
    if (wantedDocument()) selected = "facturas";
  });

  // Auto-lock after some minutes without use (adjustable in Ajustes, WCAG 2.2.1).
  $effect(() => {
    if (!appLock.enabled || appLock.locked || appLock.autoLockMin === 0) return;
    const limit = appLock.autoLockMin * 60_000;
    let last = Date.now();
    const touch = () => (last = Date.now());
    const check = () => {
      if (Date.now() - last >= limit) void lockApp();
    };
    const events = ["pointerdown", "keydown", "wheel", "touchstart"] as const;
    for (const name of events) window.addEventListener(name, touch, { passive: true });
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, 15_000);
    return () => {
      for (const name of events) window.removeEventListener(name, touch);
      document.removeEventListener("visibilitychange", check);
      clearInterval(timer);
    };
  });
</script>

{#if !appLock.ready}
  <!-- Reading the lock state: nothing to show yet. -->
{:else if appLock.locked}
  <LockScreen />
{:else}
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
            <Facturas />
          {:else if tab.id === "editor"}
            <EditorHome />
          {:else}
            <Ajustes />
          {/if}
        {/if}
      </div>
    {/each}
  </main>
{/if}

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

  /* Phone: name and theme switch on one row, the tabs below across the width. */
  @media (max-width: 40rem) {
    .app-header {
      align-items: center;
      column-gap: var(--space-2);
      padding: var(--space-1) var(--space-2) 0;
    }
    .header-tools {
      order: 1;
    }
    .app-header > :global(.tabs) {
      order: 2;
      flex-basis: 100%;
    }
    main {
      padding-inline: var(--space-2);
    }
  }
</style>
