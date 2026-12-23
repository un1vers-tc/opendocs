<script lang="ts">
  import { es } from "../i18n/es";
  import Icon from "./Icon.svelte";
  import { getTheme, setTheme } from "./theme.svelte";
  import { announce } from "./toast.svelte";

  interface Props {
    /** At the side bar: the drawing above small words. */
    rail?: boolean;
  }

  let { rail = false }: Props = $props();
  const dark = $derived(getTheme() === "dark");

  function toggle(): void {
    setTheme(dark ? "light" : "dark");
    announce(getTheme() === "dark" ? es.theme.nowDark : es.theme.nowLight);
  }
</script>

<!-- A pressed button: state is exposed with aria-pressed and a visible "Sí / No". -->
<button type="button" class:btn={!rail} class:rail aria-pressed={dark} onclick={toggle}>
  <Icon name={dark ? "moon" : "sun"} />
  <span>{es.theme.toggle}</span>
  <span class="state" aria-hidden="true">{dark ? es.theme.on : es.theme.off}</span>
</button>

<style>
  .state {
    padding: 0 var(--space-2);
    border: 1px solid currentColor;
    border-radius: 1em;
    font-size: 0.875em;
    line-height: 1.4;
  }
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    width: 100%;
    padding: var(--space-2) var(--space-1);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-muted);
    font-size: 0.875rem;
    line-height: 1.2;
    text-align: center;
    cursor: pointer;
  }
  .rail:hover {
    background: var(--surface-2);
  }
</style>
