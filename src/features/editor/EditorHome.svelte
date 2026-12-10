<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Tabs from "../../lib/ui/Tabs.svelte";
  import Hoja from "../hoja/Hoja.svelte";

  type Mode = "documento" | "hoja";

  const modes: readonly { id: Mode; label: string }[] = [
    { id: "documento", label: es.hoja.modeDocument },
    { id: "hoja", label: es.hoja.modeSheet },
  ];

  let mode = $state<Mode>("documento");
</script>

<section>
  <h2>{es.editor.title}</h2>
  <Tabs tabs={modes} bind:selected={mode} label={es.hoja.switchLabel} />

  {#each modes as m (m.id)}
    <div role="tabpanel" id="panel-{m.id}" aria-labelledby="tab-{m.id}" hidden={mode !== m.id}>
      {#if mode === m.id}
        {#if m.id === "documento"}
          <p class="muted">{es.editor.intro}</p>
        {:else}
          <Hoja />
        {/if}
      {/if}
    </div>
  {/each}
</section>
