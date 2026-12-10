<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { announce } from "../../lib/ui/toast.svelte";
</script>

<section>
  <h2 tabindex="-1">{es.facturas.title}</h2>
  <p>
    <button
      type="button"
      class="btn btn-primary btn-big"
      onclick={() => announce(es.facturas.comingSoon)}
    >
      <span aria-hidden="true">➕</span>
      {es.facturas.newInvoice}
    </button>
  </p>
  <p class="muted">{es.facturas.intro}</p>
</section>
