<script lang="ts">
  import { wantedDocument } from "../lib/navigate.svelte";
  import { es } from "../lib/i18n/es";
  import type { IconName } from "../lib/ui/Icon.svelte";
  import Tabs from "../lib/ui/Tabs.svelte";
  import ThemeToggle from "../lib/ui/ThemeToggle.svelte";
  import Toaster from "../lib/ui/Toaster.svelte";
  import Facturas from "../features/facturas/Facturas.svelte";
  import EditorHome from "../features/editor/EditorHome.svelte";
  import Ajustes from "../features/ajustes/Ajustes.svelte";
  import { appLock, lockApp, loadLock } from "../lib/lock.svelte";
  import LockScreen from "./LockScreen.svelte";

  type TabId = "facturas" | "editor" | "ajustes";

  const tabs: readonly { id: TabId; label: string; short?: string; icon: IconName }[] = [
    { id: "facturas", label: es.tabs.facturas, short: es.tabs.facturasShort, icon: "invoice" },
    { id: "editor", label: es.tabs.editor, icon: "doc" },
    { id: "ajustes", label: es.tabs.ajustes, icon: "settings" },
  ];

  /** Narrow: the sections go in a row at the bottom (same width as in the styles). */
  const narrow = typeof matchMedia === "function" ? matchMedia("(max-width: 40rem)") : null;
  let vertical = $state(!narrow?.matches);
  $effect(() => {
    const update = () => (vertical = !narrow?.matches);
    narrow?.addEventListener("change", update);
    return () => narrow?.removeEventListener("change", update);
  });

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

  <div class="shell">
  <header class="rail">
    <h1>{es.app.name}</h1>
    <Tabs {tabs} bind:selected label={es.tabs.label} {vertical} />
    <div class="tools"><ThemeToggle rail /></div>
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
  </div>
{/if}

<Toaster />

<style>
  .shell {
    display: grid;
    grid-template-columns: 7rem minmax(0, 1fr);
    min-height: 100vh;
  }

  .rail {
    --focus: var(--accent);
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100vh;
    overflow-y: auto;
    padding: var(--space-3) 0 var(--space-3) var(--space-2);
    background: var(--rail);
    color: var(--on-rail);
  }
  /* Inside the edge, which would cut it. */
  .rail :global(:focus-visible) {
    outline-offset: -3px;
  }

  h1 {
    margin: 0;
    padding-inline-end: var(--space-2);
    font-size: 1.25rem;
    font-weight: 800;
    text-align: center;
  }

  .tools {
    margin-top: auto;
    padding-inline-end: var(--space-2);
  }

  main {
    width: 100%;
    max-width: 76rem;
    margin: 0 auto;
    padding: var(--space-4) var(--space-4) 5rem;
  }

  main:focus {
    outline: none;
  }

  /* Phone: the sections at the bottom, always in sight; the theme is changed in Ajustes. */
  @media (max-width: 40rem) {
    .shell {
      display: flex;
      flex-direction: column;
    }
    .rail {
      order: 2;
      top: auto;
      bottom: 0;
      z-index: 20;
      --focus: var(--primary-hover);
      height: auto;
      padding: 0 var(--space-2) env(safe-area-inset-bottom, 0px);
      overflow: visible;
      border-top: 1px solid var(--line);
      border-radius: 1.25rem 1.25rem 0 0;
      background: var(--bg);
      box-shadow: 0 -0.25rem 1.25rem rgb(43 20 87 / 0.12);
    }
    h1 {
      position: absolute;
      width: 1px;
      height: 1px;
      margin: -1px;
      padding: 0;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
    .tools {
      display: none;
    }
    main {
      flex: 1;
      padding: var(--space-3) var(--space-3) var(--space-4);
    }
    :global(:root:has(.rail)) {
      --bar: 4.375rem;
    }
  }
  /* With the keyboard up there is no room for it: it waits at the end of the page. */
  @media (max-width: 40rem) and (max-height: 26rem) {
    .rail {
      position: static;
    }
    :global(:root:has(.rail)) {
      --bar: 0px;
    }
  }
</style>
