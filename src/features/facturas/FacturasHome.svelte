<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import { announce } from "../../lib/ui/toast.svelte";
</script>

<section class="facturas">
  <h2>{es.facturas.title}</h2>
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

<style>
  /* Larger text for a user who is not comfortable with computers. */
  .facturas {
    font-size: 1.125rem;
  }
</style>
