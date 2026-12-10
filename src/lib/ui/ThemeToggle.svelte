<script lang="ts">
  import { es } from "../i18n/es";
  import { getTheme, setTheme } from "./theme.svelte";
  import { announce } from "./toast.svelte";

  const dark = $derived(getTheme() === "dark");

  function toggle(): void {
    setTheme(dark ? "light" : "dark");
    announce(getTheme() === "dark" ? es.theme.nowDark : es.theme.nowLight);
  }
</script>

<!-- A pressed button: state is exposed with aria-pressed and a visible "Sí / No". -->
<button type="button" class="btn" aria-pressed={dark} onclick={toggle}>
  <span aria-hidden="true">{dark ? "🌙" : "☀️"}</span>
  <span>{es.theme.toggle}</span>
  <span class="state" aria-hidden="true">{dark ? es.theme.on : es.theme.off}</span>
</button>

<style>
  .state {
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: 0.875rem;
  }
</style>
