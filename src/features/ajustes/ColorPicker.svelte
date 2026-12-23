<!-- Main colour of the app on this device: each option has its name, not only its colour. -->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { COLORS, getColor, setColor, type Color } from "../../lib/ui/color.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;

  function choose(color: Color): void {
    setColor(color);
    announce(t.colorNow.replace("{color}", t.colors[color]), "ok");
  }
</script>

<fieldset class="choices">
  <legend>{t.color}</legend>
  {#each COLORS as color (color)}
    <label class="choice">
      <input type="radio" name="app_color" value={color} checked={getColor() === color} onchange={() => choose(color)} />
      <span class="dot {color}" aria-hidden="true"></span>
      {t.colors[color]}
    </label>
  {/each}
</fieldset>

<style>
  .dot {
    width: 1.75rem;
    height: 1.75rem;
    border: 1px solid var(--border);
    border-radius: 50%;
    background: var(--dot);
  }
  .morado {
    --dot: #5e22bb;
  }
  .azul {
    --dot: #0156b5;
  }
  .verde {
    --dot: #026337;
  }
  .rojo {
    --dot: #a7001c;
  }
  .rosa {
    --dot: #aa005f;
  }
  .naranja {
    --dot: #9a4303;
  }
  .grafito {
    --dot: #32353f;
  }
</style>
