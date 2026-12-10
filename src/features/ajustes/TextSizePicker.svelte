<!-- Text size of the whole app on this device (WCAG 1.4.4). -->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { getTextSize, setTextSize, TEXT_SIZES, type TextSize } from "../../lib/ui/textSize.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  const help = "text-size-help";

  function choose(size: TextSize): void {
    setTextSize(size);
    announce(t.textSizeNow.replace("{size}", t.textSizes[size]));
  }
</script>

<fieldset class="choices" aria-describedby={help}>
  <legend>{t.textSize}</legend>
  <p id={help} class="muted">{t.textSizeHelp}</p>
  {#each TEXT_SIZES as size (size)}
    <label class="choice">
      <input
        type="radio"
        name="text_size"
        value={size}
        checked={getTextSize() === size}
        onchange={() => choose(size)}
      />
      {t.textSizes[size]}
    </label>
  {/each}
</fieldset>

<style>
  fieldset {
    border: none;
    padding: 0;
    margin: var(--space-3) 0 0;
  }
  legend {
    font-weight: 700;
    padding: 0;
    margin-bottom: var(--space-1);
  }
</style>
