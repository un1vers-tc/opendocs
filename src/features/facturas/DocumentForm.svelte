<!--
  Draft of an invoice, quote, delivery note or corrective invoice. Totals are
  computed live with the same rules as the core (src/lib/money.ts); every
  change is saved by itself after a short pause. The list under the form says
  what is still missing to issue it.
-->
<script lang="ts">
  import Icon from "../../lib/ui/Icon.svelte";
  import { focusLater } from "../../lib/ui/focusLater";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { errorMessage, fieldMessage } from "../../lib/api/errors";
  import { bringTalonario, talonario, type Talonario } from "../../lib/api/sync";
  import {
    deleteDocument,
    getDocument,
    getTaxSettings,
    issueDocument,
    issueProblems,
    previewNumber,
    listCatalogue,
    listClients,
    saveDocument,
    setupStatus,
  } from "../../lib/api/facturas";
  import type {
    CatalogueItem,
    Client,
    Document,
    DocumentInput,
    IvaMode,
    Problem,
    TaxSettings,
    Unit,
  } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import { formatCents, formatEuros, lineAmount, totals, type Totals } from "../../lib/money";
  import { formatMilli, formatPercent, parseCents, parseMilli } from "../../lib/numbers";
  import Button from "../../lib/ui/Button.svelte";
  import Combobox from "../../lib/ui/Combobox.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import ClientForm from "./ClientForm.svelte";
  import KindMark from "./KindMark.svelte";
  import { documentName } from "./labels";

  /** Focus targets when a delete asks for confirmation (WCAG 2.4.3). */
  const KEEP = '[data-confirm="no"]';
  const START = '[data-confirm="start"]';

  interface Props {
    id: string;
    onclose: () => void;
    /** The document was issued (or finalised). */
    onissued?: (doc: Document) => void;
    /** Pause before saving, in milliseconds (0 in tests). */
    saveDelay?: number;
  }

  let { id, onclose, onissued, saveDelay = 800 }: Props = $props();
  const f = es.facturas;
  const t = f.form;
  const UNITS: Unit[] = ["m2", "ml", "h", "ud"];

  interface LineDraft {
    key: number;
    catalogue_item_id: string | null;
    description: string;
    quantity: string;
    unit: Unit;
    price: string;
  }
  interface LineCheck {
    quantity?: string;
    price?: string;
    amount: number | null;
  }

  let doc = $state<Document | null>(null);
  let clients = $state<Client[]>([]);
  let catalogue = $state<CatalogueItem[]>([]);
  let tax = $state<TaxSettings | null>(null);

  let clientId = $state<string | null>(null);
  let clientQuery = $state("");
  let issueDate = $state("");
  let operationDate = $state("");
  let dueDate = $state("");
  let ivaMode = $state<IvaMode>("general");
  let irpfBp = $state(0);
  let notes = $state("");
  let reason = $state("");
  /** Marked for the device that holds the talonario to issue it. */
  let ready = $state(false);
  /** This device holds the talonario (it can issue facturas). */
  let holds = $state(true);
  /** Who holds the talonario, to offer «Traer el talonario» here (REVIEW-phase3 L14). */
  let talon = $state<Talonario | null>(null);
  let bringing = $state(false);
  const fiscal = $derived(doc?.kind === "factura" || doc?.kind === "rectificativa");
  let lines = $state<LineDraft[]>([]);

  let problems = $state<Problem[]>([]);
  let saveState = $state<"saved" | "saving" | "invalid" | "error">("saved");
  let newClientOpen = $state(false);
  let clientBusy = $state(false);
  let confirming = $state(false);
  let issueOpen = $state(false);
  let issuing = $state(false);
  let nextNumber = $state<string | null>(null);
  let missingTitle: HTMLElement | undefined = $state();
  let linesBox: HTMLElement | undefined = $state();
  let clientBox: HTMLElement | undefined = $state();
  let datesBox: HTMLElement | undefined = $state();
  let editClientOpen = $state(false);
  let nextKey = 0;

  const corrective = $derived(doc?.kind === "rectificativa");

  function blankLine(): LineDraft {
    return { key: nextKey++, catalogue_item_id: null, description: "", quantity: "", unit: "m2", price: "" };
  }

  function ivaBpFor(mode: IvaMode): number {
    if (!tax || mode === "isp") return 0;
    return mode === "reducido" ? tax.iva_reducido_bp : tax.iva_general_bp;
  }

  /** Parses every line once: errors to show, amounts, and the input to save. */
  const built = $derived.by(() => {
    const checks = new Map<number, LineCheck>();
    const input: DocumentInput = {
      client_id: clientId,
      issue_date: issueDate || null,
      operation_date: operationDate || null,
      due_date: dueDate || null,
      iva_mode: ivaMode,
      irpf_bp: irpfBp,
      lines: [],
      notes,
      rectification_reason: reason.trim() || null,
      ready_to_issue: ready,
    };
    let valid = true;
    for (const line of lines) {
      const check: LineCheck = { amount: null };
      checks.set(line.key, check);
      if (!line.description.trim() && !line.quantity.trim() && !line.price.trim()) continue;
      const quantity = line.quantity.trim() ? parseMilli(line.quantity) : { ok: true as const, value: 0 };
      const price = line.price.trim() ? parseCents(line.price) : { ok: true as const, value: 0 };
      if (!quantity.ok) check.quantity = fieldMessage("quantity", quantity.error);
      if (!price.ok) check.price = fieldMessage("unit_price", price.error);
      if (!quantity.ok || !price.ok) {
        valid = false;
        continue;
      }
      try {
        check.amount = lineAmount(quantity.value, price.value);
      } catch {
        check.price = fieldMessage("unit_price", "amount_out_of_range");
        valid = false;
        continue;
      }
      input.lines.push({
        catalogue_item_id: line.catalogue_item_id,
        description: line.description,
        quantity_milli: quantity.value,
        unit: line.unit,
        unit_price_cents: price.value,
      });
    }
    const ivaBp = corrective && doc ? doc.iva_bp : ivaBpFor(ivaMode);
    const irpf = corrective && doc ? doc.irpf_bp : irpfBp;
    let sums: Totals | null = null;
    try {
      sums = totals(
        [...checks.values()].map((c) => c.amount ?? 0),
        ivaBp,
        irpf,
      );
    } catch {
      valid = false;
    }
    return { input, checks, valid, sums, ivaBp, irpf };
  });

  onMount(async () => {
    try {
      const [loaded, clientList, items, taxSettings, status] = await Promise.all([
        getDocument(id),
        listClients(),
        listCatalogue(),
        getTaxSettings(),
        setupStatus().catch(() => null),
      ]);
      holds = status?.holds_numbering ?? true;
      if (!holds) talon = await talonario().catch(() => null);
      ready = loaded.ready_to_issue;
      clients = clientList;
      catalogue = items;
      tax = taxSettings;
      clientId = loaded.client_id;
      clientQuery =
        clientList.find((c) => c.id === loaded.client_id)?.name ?? loaded.client?.name ?? "";
      issueDate = loaded.issue_date ?? "";
      operationDate = loaded.operation_date ?? "";
      dueDate = loaded.due_date ?? "";
      ivaMode = loaded.iva_mode;
      irpfBp = loaded.irpf_bp;
      notes = loaded.notes;
      reason = loaded.rectification_reason ?? "";
      lines = loaded.lines.map((line) => ({
        key: nextKey++,
        catalogue_item_id: line.catalogue_item_id,
        description: line.description,
        quantity: formatMilli(line.quantity_milli),
        unit: line.unit,
        price: formatCents(line.unit_price_cents),
      }));
      if (lines.length === 0) lines = [blankLine()];
      doc = loaded;
      problems = await issueProblems(id);
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  });

  // Autosave: after a pause, send the draft if it changed and every number is valid.
  let lastSaved: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!doc) return;
    const { input, valid } = built;
    const json = JSON.stringify(input);
    untrack(() => {
      if (lastSaved === null) {
        lastSaved = json;
        return;
      }
      clearTimeout(timer);
      timer = undefined;
      if (!valid) {
        saveState = "invalid";
        return;
      }
      if (json === lastSaved) {
        if (saveState === "invalid") saveState = "saved";
        return;
      }
      saveState = "saving";
      timer = setTimeout(() => void save(json, input), saveDelay);
    });
  });

  async function save(json: string, input: DocumentInput): Promise<void> {
    timer = undefined;
    try {
      const saved = await saveDocument(id, input);
      lastSaved = json;
      doc = saved;
      if (saveState === "saving") saveState = "saved";
      problems = await issueProblems(id);
    } catch (error) {
      saveState = "error";
      announce(`${t.saveFailed} ${errorMessage(error)}`, "error");
    }
  }

  onDestroy(() => {
    // Leaving the screen: send what is pending straight away.
    if (timer !== undefined && built.valid) {
      clearTimeout(timer);
      void saveDocument(id, $state.snapshot(built.input)).catch((error: unknown) =>
        announce(`${t.saveFailed} ${errorMessage(error)}`, "error"),
      );
    }
  });

  // Typing another name unselects the client.
  $effect(() => {
    const selected = clients.find((c) => c.id === clientId);
    if (clientId && (!selected || selected.name !== clientQuery)) clientId = null;
  });

  function pick(line: LineDraft, itemId: string): void {
    const item = catalogue.find((i) => i.id === itemId);
    line.catalogue_item_id = item?.id ?? null;
    if (!item) return;
    line.description = item.description;
    line.unit = item.unit;
    line.price = formatCents(item.unit_price_cents);
    if (!line.quantity.trim()) line.quantity = "1";
  }

  async function focusLine(key: number | null): Promise<void> {
    await tick();
    const target =
      key === null
        ? linesBox?.querySelector<HTMLElement>("[data-add-line]")
        : linesBox?.querySelector<HTMLElement>(`[data-line-description="${key}"]`);
    target?.focus();
  }

  async function addLine(): Promise<void> {
    const line = blankLine();
    lines.push(line);
    await focusLine(line.key);
  }

  async function removeLine(index: number): Promise<void> {
    lines.splice(index, 1);
    announce(t.lineRemoved);
    await focusLine(lines[index]?.key ?? lines[index - 1]?.key ?? null);
  }

  async function clientSaved(client: Client): Promise<void> {
    newClientOpen = false;
    editClientOpen = false;
    clients = await listClients();
    clientId = client.id;
    clientQuery = client.name;
    if (problems.length > 0) problems = await issueProblems(id);
  }

  const selectedClient = $derived(clients.find((c) => c.id === clientId) ?? null);

  /** The control that fixes `problem`, if it is on this form (WCAG 3.3.3). */
  function problemTarget(problem: Problem): HTMLElement | null {
    const one = (box: HTMLElement | undefined, selector: string): HTMLElement | null =>
      box?.querySelector<HTMLElement>(selector) ?? null;
    switch (problem.field) {
      case "client":
      case "client_nif":
      case "client_address":
        return one(clientBox, "input");
      case "rectification_reason":
        return one(clientBox, '[name="rectification_reason"]');
      case "issue_date":
      case "due_date":
        return one(datesBox, `[name="${problem.field}"]`);
      case "lines": {
        const index =
          problem.code === "description_required"
            ? lines.findIndex((l) => !l.description.trim())
            : problem.code === "quantity_required"
              ? lines.findIndex((l) => {
                  const q = parseMilli(l.quantity);
                  return !l.quantity.trim() || (q.ok && q.value === 0);
                })
              : 0;
        const key = lines[Math.max(index, 0)]?.key;
        return key === undefined
          ? one(linesBox, "[data-add-line]")
          : one(linesBox, `[data-line-description="${key}"]`);
      }
      default:
        return null;
    }
  }

  /** Saves now whatever is pending. False if the form has wrong numbers or saving failed. */
  async function flush(): Promise<boolean> {
    if (!built.valid) return false;
    clearTimeout(timer);
    timer = undefined;
    const json = JSON.stringify(built.input);
    if (json !== lastSaved) await save(json, $state.snapshot(built.input));
    return saveState !== "error";
  }

  async function bring(): Promise<void> {
    if (bringing) return;
    bringing = true;
    const tt = es.sync.talonario;
    try {
      const move = await bringTalonario();
      talon = move.talonario;
      if (move.result === "received" || move.result === "already_holder") {
        holds = true;
        announce(tt.received, "ok");
      } else if (move.result === "waiting") {
        announce(tt.waiting.replace("{nombre}", talon.holder_name ?? es.sync.unknownDevice), "ok");
      } else announce(tt.refused, "error");
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      bringing = false;
    }
  }

  async function startIssue(): Promise<void> {
    if (issuing) return;
    issuing = true;
    try {
      if (!(await flush())) {
        announce(t.unsaved, "error");
        return;
      }
      problems = await issueProblems(id);
      if (problems.length > 0) {
        announce(f.issue.fixFirst, "error");
        await tick();
        missingTitle?.focus();
        return;
      }
      nextNumber = await previewNumber(id);
      issueOpen = true;
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      issuing = false;
    }
  }

  async function confirmIssue(): Promise<void> {
    if (issuing) return;
    issuing = true;
    try {
      const issued = await issueDocument(id);
      issueOpen = false;
      announce(f.issue.done.replace("{nombre}", documentName(issued)), "ok");
      onissued?.(issued);
    } catch (error) {
      issueOpen = false;
      announce(errorMessage(error), "error");
    } finally {
      issuing = false;
    }
  }

  async function removeDraft(): Promise<void> {
    clearTimeout(timer);
    timer = undefined;
    try {
      await deleteDocument(id);
      announce(t.removed, "ok");
      onclose();
    } catch (error) {
      announce(errorMessage(error), "error");
    }
  }

  const irpfOptions = $derived(
    [...new Set([...(tax?.irpf_options_bp ?? [0]), irpfBp])].sort((a, b) => a - b),
  );
  const activeItems = $derived(catalogue.filter((i) => i.active));
  const saveText = $derived(
    { saved: t.saved, saving: t.saving, invalid: t.unsaved, error: t.saveFailed }[saveState],
  );
</script>

{#if !doc}
  <h2 tabindex="-1">{f.loading}</h2>
{:else}
  <div class="heading">
  <KindMark kind={doc.kind} big />
  <h2 tabindex="-1">{documentName(doc)}</h2>
  <p class="save-state" class:warn={saveState === "invalid" || saveState === "error"}>
    {#if saveState === "invalid" || saveState === "error"}<Icon name="warn" />{/if}
    {saveText}
  </p>
  </div>

  <div class="work">
  <div class="data">
  <section class="sheet" aria-labelledby="client-title" bind:this={clientBox}>
    <h3 id="client-title">{t.client}</h3>
    {#if corrective}
      <p>{doc.client?.name ?? f.noClient}</p>
      <p class="muted">{t.clientFixed}</p>
      <Field label={t.reason} name="rectification_reason" multiline required bind:value={reason} />
    {:else}
      <Combobox
        label={t.client}
        hint={t.clientHint}
        options={clients.map((c) => ({ value: c.id, label: c.name, detail: c.nif || undefined }))}
        bind:query={clientQuery}
        onselect={(option) => (clientId = option.value)}
      />
      <Button icon="add" onclick={() => (newClientOpen = true)}>
        {t.newClient}
      </Button>
      {#if selectedClient}
        <Button icon="edit" onclick={() => (editClientOpen = true)}>
          {t.editClient}
        </Button>
      {/if}
    {/if}
  </section>

  <section class="sheet" aria-labelledby="dates-title" bind:this={datesBox}>
    <h3 id="dates-title">{t.dates}</h3>
    <div class="row">
      <Field
        label={t.issueDate}
        hint={t.issueDateHint}
        type="date"
        name="issue_date"
        bind:value={issueDate}
      />
      <Field label={t.operationDate} type="date" name="operation_date" bind:value={operationDate} />
      <Field label={t.dueDate} type="date" name="due_date" bind:value={dueDate} />
    </div>
  </section>

  <section class="sheet" aria-labelledby="lines-title" bind:this={linesBox}>
    <h3 id="lines-title">{t.lines}</h3>
    {#each lines as line, index (line.key)}
      {@const check = built.checks.get(line.key)}
      <fieldset class="line">
        <legend>{t.line.replace("{n}", String(index + 1))}</legend>
        {#if activeItems.length > 0}
          <Field label={t.pick}>
            {#snippet children(control)}
              <select
                id={control.id}
                class="control"
                value={line.catalogue_item_id ?? ""}
                onchange={(e) => pick(line, e.currentTarget.value)}
              >
                <option value="">{t.pickNone}</option>
                {#each activeItems as item (item.id)}
                  <option value={item.id}>{item.description}</option>
                {/each}
              </select>
            {/snippet}
          </Field>
        {/if}
        <Field
          label={t.description}
          data-line-description={line.key}
          autocomplete="off"
          bind:value={line.description}
        />
        <div class="row">
          <Field
            label={t.quantity}
            inputmode="decimal"
            autocomplete="off"
            bind:value={line.quantity}
            error={check?.quantity}
          />
          <Field label={t.unit}>
            {#snippet children(control)}
              <select id={control.id} class="control" bind:value={line.unit}>
                {#each UNITS as unit (unit)}
                  <option value={unit}>{f.unitNames[unit]}</option>
                {/each}
              </select>
            {/snippet}
          </Field>
          <Field
            label={t.price}
            inputmode="decimal"
            autocomplete="off"
            bind:value={line.price}
            error={check?.price}
          />
        </div>
        <div class="line-end">
          <p class="amount">
            {t.amount}: <strong>{formatEuros(check?.amount ?? 0)}</strong>
          </p>
          <Button variant="danger" onclick={() => removeLine(index)}>
            {t.removeLine.replace("{n}", String(index + 1))}
          </Button>
        </div>
      </fieldset>
    {/each}
    <Button icon="add" data-add-line onclick={addLine}>
      {t.addLine}
    </Button>
  </section>

  <section class="sheet" aria-labelledby="tax-title">
    <h3 id="tax-title">{t.tax}</h3>
    {#if corrective}
      <p class="muted">{t.ivaFixed}</p>
    {:else}
      <fieldset class="choices">
        <legend>{t.iva}</legend>
        {#each [["general", t.ivaGeneral.replace("{p}", formatPercent(ivaBpFor("general")))], ["reducido", t.ivaReducido.replace("{p}", formatPercent(ivaBpFor("reducido")))], ["isp", t.ivaIsp]] as const as [mode, label] (mode)}
          <label class="choice">
            <input type="radio" name="iva-{id}" value={mode} bind:group={ivaMode} />
            {label}
          </label>
        {/each}
      </fieldset>
      <fieldset class="choices">
        <legend>{t.irpf}</legend>
        {#each irpfOptions as rate (rate)}
          <label class="choice">
            <input type="radio" name="irpf-{id}" value={rate} bind:group={irpfBp} />
            {formatPercent(rate)} %
          </label>
        {/each}
      </fieldset>
    {/if}
    <Field label={t.notes} multiline bind:value={notes} />
  </section>

  </div>

  <div class="bill sheet {doc.kind}">
  <section aria-labelledby="totals-title" class="totals">
    <h3 id="totals-title">{t.totals}</h3>
    {#if built.sums}
      <dl>
        <dt>{t.base}</dt>
        <dd>{formatEuros(built.sums.base_cents)}</dd>
        <dt>
          {ivaMode === "isp" ? t.ivaAmountIsp : t.ivaAmount.replace("{p}", formatPercent(built.ivaBp))}
        </dt>
        <dd>{formatEuros(built.sums.iva_cents)}</dd>
        {#if built.irpf > 0}
          <dt>{t.irpfAmount.replace("{p}", formatPercent(built.irpf))}</dt>
          <dd>−{formatEuros(built.sums.irpf_cents)}</dd>
        {/if}
        <dt class="total">{t.total}</dt>
        <dd class="total">{formatEuros(built.sums.total_cents)}</dd>
      </dl>
    {/if}
  </section>

  <section aria-labelledby="missing-title" class="missing">
    {#if problems.length > 0}
      <h3 id="missing-title" tabindex="-1" bind:this={missingTitle}>{t.missing}</h3>
      <p class="muted">{t.missingHint}</p>
      <ul>
        {#each problems as problem (`${problem.field}.${problem.code}`)}
          {@const target = problemTarget(problem)}
          <li>
            {#if target}
              <Button onclick={() => problemTarget(problem)?.focus()}>
                {fieldMessage(problem.field, problem.code)}
              </Button>
            {:else}
              {fieldMessage(problem.field, problem.code)}
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <h3 id="missing-title">{t.ready}</h3>
    {/if}
  </section>

  {#if doc.status === "borrador" && fiscal && !holds}
    <!-- Without the talonario this device cannot number facturas: it marks them for the one that can. -->
    <p id="ready-hint">{t.readyHint}</p>
    <label class="ready">
      <input type="checkbox" bind:checked={ready} aria-describedby="ready-hint" />
      {t.readyToIssue}
    </label>
    {#if talon?.holder_linked && !talon.is_this_device}
      <p><Button busy={bringing} onclick={bring}>{es.sync.talonario.bring}</Button></p>
    {/if}
  {:else if doc.status === "borrador"}
    <p>
      <Button variant="primary" big busy={issuing} onclick={startIssue}>{f.issue[doc.kind]}</Button>
    </p>
  {/if}

  <p class="danger-zone">
    {#if confirming}
      <span role="alert" class="confirm">{t.confirmRemove}</span>
      <Button variant="danger" onclick={removeDraft}>{f.clientsScreen.confirmYes}</Button>
      <Button data-confirm="no" onclick={() => ((confirming = false), void focusLater(START))}>
        {f.clientsScreen.confirmNo}
      </Button>
    {:else}
      <Button
        variant="danger"
        data-confirm="start"
        onclick={() => ((confirming = true), void focusLater(KEEP))}
      >
        {doc.status === "borrador" ? t.remove : t.removeDoc}
      </Button>
    {/if}
  </p>

  </div>
  </div>

  <Dialog bind:open={issueOpen} title={f.issue.confirmTitle}>
    {#if nextNumber}<p><strong>{f.issue.willGet.replace("{n}", nextNumber)}</strong></p>{/if}
    <p>{doc.kind === "factura" || doc.kind === "rectificativa" ? f.issue.confirmFiscal : f.issue.confirmOther}</p>
    <p><strong>{f.form.total}: {formatEuros(doc.total_cents)}</strong></p>
    {#snippet actions()}
      <Button variant="primary" busy={issuing} onclick={confirmIssue}>{f.issue.confirm}</Button>
    {/snippet}
  </Dialog>

  <Dialog bind:open={editClientOpen} title={t.editClient}>
    {#if editClientOpen && selectedClient}
      <ClientForm
        formId="edit-client-form"
        id={selectedClient.id}
        initial={{
          name: selectedClient.name,
          nif: selectedClient.nif,
          address: selectedClient.address,
          postal_code: selectedClient.postal_code,
          city: selectedClient.city,
          province: selectedClient.province,
          country: selectedClient.country,
          email: selectedClient.email,
          phone: selectedClient.phone,
          notes: selectedClient.notes,
        }}
        onsaved={clientSaved}
        bind:busy={clientBusy}
      />
    {/if}
    {#snippet actions()}
      <Button type="submit" form="edit-client-form" variant="primary" busy={clientBusy}>
        {f.clientsScreen.save}
      </Button>
    {/snippet}
  </Dialog>

  <Dialog bind:open={newClientOpen} title={t.newClient}>
    {#if newClientOpen}
      <ClientForm
        formId="new-client-form"
        id={null}
        initial={{
          name: clientQuery,
          nif: "",
          address: "",
          postal_code: "",
          city: "",
          province: "",
          country: "ES",
          email: "",
          phone: "",
          notes: "",
        }}
        onsaved={clientSaved}
        bind:busy={clientBusy}
      />
    {/if}
    {#snippet actions()}
      <Button type="submit" form="new-client-form" variant="primary" busy={clientBusy}>
        {f.clientsScreen.save}
      </Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .heading {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin-bottom: var(--space-3);
  }
  .heading > * {
    margin: 0;
  }
  .save-state {
    display: inline-flex;
    align-items: center;
    gap: 0.375em;
    color: var(--text-muted);
  }
  .save-state.warn {
    color: var(--warn);
    font-weight: 600;
  }
  /* The data at the left; what it adds up to, always in sight at the right. */
  .work {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 21rem;
    align-items: start;
    gap: var(--space-3);
  }
  .bill {
    position: sticky;
    top: var(--space-3);
    max-height: calc(100vh - 2 * var(--space-3));
    overflow-y: auto;
    border-top: 0.375rem solid var(--primary);
  }
  .bill.presupuesto {
    border-top-color: var(--quote);
  }
  .bill.albaran {
    border-top-color: var(--note);
  }
  .bill.rectificativa {
    border-top-color: var(--corrective);
  }
  @media (max-width: 68rem) {
    .work {
      grid-template-columns: minmax(0, 1fr);
      gap: 0;
    }
    .bill {
      position: static;
      max-height: none;
    }
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0 var(--space-3);
  }
  .row > :global(*) {
    flex: 1 1 11rem;
    min-width: 0;
  }
  /* Each work is a line of the invoice, with a rule under it. */
  .line {
    margin-bottom: var(--space-3);
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--line);
  }
  .line legend {
    color: var(--text-muted);
    font-weight: 600;
  }
  .line-end {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .amount {
    margin: 0;
    font-size: 1.25rem;
  }
  .totals dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-1) var(--space-3);
    margin: 0 0 var(--space-3);
  }
  .totals dd {
    margin: 0;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .totals .total {
    margin-top: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--border);
    font-weight: 800;
    font-size: 1.625rem;
    letter-spacing: -0.01em;
  }
  .totals :is(dt, dd).total {
    margin-inline: 0;
  }
  .totals dl {
    column-gap: 0;
  }
  .missing {
    margin-bottom: var(--space-3);
  }
  .missing h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-1);
  }
  .missing ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .missing li {
    margin-bottom: var(--space-2);
  }
  .missing li :global(.btn) {
    width: 100%;
    justify-content: flex-start;
    background: var(--warn-bg);
    color: var(--warn);
    text-align: start;
  }
  .bill :global(.btn-big) {
    width: 100%;
  }
  .ready {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    font-size: 1.125rem;
    font-weight: 700;
    margin-bottom: var(--space-4);
  }
  .ready input {
    width: 1.75rem;
    height: 1.75rem;
  }
  .danger-zone {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
  }
  .confirm {
    font-weight: 600;
    color: var(--danger);
  }
</style>
