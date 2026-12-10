<!--
  Root of "Facturas y albaranes". Shows the first-run wizard until the
  contractor's details exist, then the home screen. When the view changes,
  focus goes to the new heading so screen-reader users know where they are.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { setupStatus } from "../../lib/api/facturas";
  import { es } from "../../lib/i18n/es";
  import FacturasHome from "./FacturasHome.svelte";
  import SetupWizard from "./SetupWizard.svelte";

  type View = "loading" | "setup" | "home";
  let view = $state<View>("loading");
  let root: HTMLElement | undefined = $state();

  onMount(async () => {
    try {
      const status = await setupStatus();
      view = status.installed && status.has_issuer ? "home" : "setup";
    } catch {
      // Outside the installed app (browser preview): nothing can be saved.
      view = "home";
    }
  });

  async function go(next: View): Promise<void> {
    view = next;
    await tick();
    root?.querySelector<HTMLElement>("h2")?.focus();
  }
</script>

<div bind:this={root} class="facturas">
  {#if view === "loading"}
    <p role="status">{es.facturas.loading}</p>
  {:else if view === "setup"}
    <SetupWizard ondone={() => go("home")} />
  {:else}
    <FacturasHome />
  {/if}
</div>

<style>
  /* Larger text for a user who is not comfortable with computers. */
  .facturas {
    font-size: 1.125rem;
  }
</style>
