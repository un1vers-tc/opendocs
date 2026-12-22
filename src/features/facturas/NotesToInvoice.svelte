<!--
  Several delivery notes of a client in one invoice. Every note still to be
  invoiced is listed by client, already ticked: usually there is only one
  button to press.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { errorMessage } from "../../lib/api/errors";
  import { invoiceNotes, pendingNotes, type ClientNotes } from "../../lib/api/tools";
  import { displayDate } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  let { onopen }: { onopen: (id: string) => void } = $props();
  const t = es.facturas.notes;
  let clients = $state<ClientNotes[] | null>(null);
  /** Notes the user took out. */
  const out = new SvelteSet<string>();
  let busy = $state(false);

  onMount(async () => {
    try {
      clients = await pendingNotes();
    } catch (error) {
      clients = [];
      announce(errorMessage(error), "error");
    }
  });

  const chosen = (client: ClientNotes) => client.notes.filter((note) => !out.has(note.id));

  async function make(client: ClientNotes): Promise<void> {
    if (busy) return;
    const notes = chosen(client);
    if (notes.length === 0) {
      announce(t.chooseOne, "error");
      return;
    }
    busy = true;
    try {
      const invoice = await invoiceNotes(notes.map((note) => note.id));
      announce(t.done, "ok");
      onopen(invoice.id);
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<h2 tabindex="-1">{t.title}</h2>
<p>{t.intro}</p>

{#if clients?.length === 0}
  <p role="status">{t.none}</p>
{/if}
{#each clients ?? [] as client (client.client_id)}
  {@const notes = chosen(client)}
  <fieldset>
    <legend>{client.client_name}</legend>
    <ul>
      {#each client.notes as note (note.id)}
        <li>
          <label>
            <input
              type="checkbox"
              checked={!out.has(note.id)}
              onchange={(e) => (e.currentTarget.checked ? out.delete(note.id) : out.add(note.id))}
            />
            <span class="name">{es.facturas.kinds.albaran} {note.display_number}</span>
            <span>{displayDate(note.issue_date)}</span>
            <strong>{formatEuros(note.total_cents)}</strong>
          </label>
        </li>
      {/each}
    </ul>
    <Button variant="primary" big {busy} onclick={() => make(client)}>
      {(notes.length === 1 ? t.makeOne : t.make)
        .replace("{n}", String(notes.length))
        .replace("{t}", formatEuros(notes.reduce((sum, note) => sum + note.total_cents, 0)))}
    </Button>
  </fieldset>
{/each}

<style>
  fieldset {
    margin: 0 0 var(--space-4);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  legend {
    padding: 0 var(--space-2);
    font-size: 1.25rem;
    font-weight: 700;
  }
  ul {
    margin: 0 0 var(--space-3);
    padding: 0;
    list-style: none;
  }
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
    min-height: var(--target);
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--border);
    cursor: pointer;
  }
  .name {
    flex: 1 1 10rem;
    font-weight: 600;
  }
  input {
    width: 1.5rem;
    height: 1.5rem;
    accent-color: var(--primary);
  }
</style>
