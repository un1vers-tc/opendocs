<!-- Every UI kit component together, for the accessibility tests. Invented data. -->
<script lang="ts">
  import Button from "../Button.svelte";
  import Combobox, { type ComboOption } from "../Combobox.svelte";
  import Dialog from "../Dialog.svelte";
  import Field from "../Field.svelte";
  import Table from "../Table.svelte";

  let name = $state("");
  let query = $state("");
  let picked = $state("");
  let open = $state(false);

  const clients: ComboOption[] = [
    { value: "c1", label: "Reformas García", detail: "B12345674" },
    { value: "c2", label: "Ana Inventada" },
    { value: "c3", label: "Pladur Ejemplo SL", detail: "A12345674" },
  ];
  const rows = [
    { id: "1", number: "2026-001", total: "255,72 €" },
    { id: "2", number: "2026-002", total: "1.210,00 €" },
  ];
</script>

<main>
  <h1>Kit</h1>
  <Field label="Nombre" bind:value={name} required hint="Como aparece en la factura" />
  <Field label="NIF" value="123" error="Revisa el NIF: parece que hay un error al escribirlo." />
  <Field label="Notas" multiline />
  <Combobox
    label="Cliente"
    options={clients}
    bind:query
    onselect={(o) => (picked = o.value)}
  />
  <p data-testid="picked">{picked}</p>
  <Button variant="primary" big onclick={() => (open = true)}>Abrir</Button>
  <Button busy>Guardando</Button>
  <Table
    caption="Facturas"
    columns={[
      { key: "number", label: "Número" },
      { key: "total", label: "Total", numeric: true },
    ]}
    {rows}
  >
    {#snippet cell(row, column)}
      {column.key === "number" ? row.number : row.total}
    {/snippet}
  </Table>
  <Dialog bind:open title="Confirmar">
    <p>¿Seguro?</p>
  </Dialog>
</main>
