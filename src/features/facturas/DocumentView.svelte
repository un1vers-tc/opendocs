<!--
  An issued document, read only: the data frozen when it was issued. From
  here the user marks it as paid, archives it, copies it, turns a quote into
  an invoice, or corrects an invoice with a corrective invoice.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import {
    duplicateDocument,
    exportDocx,
    exportPdf,
    getInvoiceSettings,
    getStyle,
    rectifyDocument,
    setArchived,
    setPayment,
  } from "../../lib/api/facturas";
  import { openOutputFolder, readBlob } from "../../lib/api/files";
  import { exactPdfAvailable, exportDocumentFile, exportExactPdf } from "../../lib/api/portable";
  import { listTemplates, type Template } from "../../lib/api/templates";
  import type { DocKind, Document, Line } from "../../lib/api/types";
  import { displayDate, todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import { formatMilli, formatPercent } from "../../lib/numbers";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { documentName, isOverdue } from "./labels";
  import { missingFor } from "../../lib/export/templateNeeds";

  interface Props {
    doc: Document;
    /** The document changed (payment, archive). */
    onchange: (doc: Document) => void;
    /** Another document was created and should be opened. */
    onopen: (id: string) => void;
    /** Quotes and delivery notes can still be edited. */
    onedit: () => void;
  }

  let { doc, onchange, onopen, onedit }: Props = $props();
  const f = es.facturas;
  const t = f.view;
  const fiscal = $derived(doc.kind === "factura" || doc.kind === "rectificativa");
  const columns: Column[] = [
    { key: "description", label: f.form.description },
    { key: "quantity", label: f.form.quantity, numeric: true },
    { key: "price", label: f.form.price, numeric: true },
    { key: "amount", label: f.form.amount, numeric: true },
  ];
  const rows = $derived(doc.lines.map((line) => ({ ...line, id: String(line.position) })));

  let busy = $state(false);
  let rectifyOpen = $state(false);
  let reason = $state("");
  let reasonError = $state<string | null>(null);
  let payOpen = $state(false);
  let payDate = $state("");
  let payError = $state<string | null>(null);
  const overdue = $derived(isOverdue(doc, todayIso()));

  /** The user's Word template (the default one comes first in the list). */
  let myTemplate = $state<Template | null>(null);
  /** LibreOffice is installed: the exact PDF of the Word template can be made. */
  let exactPdf = $state(false);

  /** «Tu plantilla … no muestra …», or null if it shows all this document needs. */
  function gapsMessage(template: Template, tags: readonly string[]): string | null {
    const gaps = missingFor(doc, tags);
    if (gaps.length === 0) return null;
    const names = new Intl.ListFormat("es", { type: "conjunction" }).format(
      gaps.map((tag) => t.tagNames[tag] ?? `{${tag}}`),
    );
    return t.templateGaps.replace("{nombre}", template.name).replace("{datos}", names);
  }
  const templateGaps = $derived(
    myTemplate?.tags ? gapsMessage(myTemplate, myTemplate.tags) : null,
  );

  onMount(async () => {
    try {
      myTemplate =
        (await listTemplates()).find((tpl) => tpl.kind === "docx_import" && tpl.tagged_blob) ??
        null;
    } catch {
      myTemplate = null; // Outside the installed app: no templates.
    }
    if (myTemplate) exactPdf = await exactPdfAvailable().catch(() => false);
  });

  async function run(action: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      announce(errorMessage(error), "error");
    } finally {
      busy = false;
    }
  }

  function askPayment(): void {
    payDate = todayIso();
    payError = null;
    payOpen = true;
  }

  const markPaid = () =>
    run(async () => {
      if (!payDate) {
        payError = fieldMessage("paid_at", "required");
        return;
      }
      if (doc.issue_date && payDate < doc.issue_date) {
        payError = fieldMessage("paid_at", "before_issue_date");
        return;
      }
      if (payDate > todayIso()) {
        payError = fieldMessage("paid_at", "after_today");
        return;
      }
      try {
        onchange(await setPayment(doc.id, "pagada", payDate));
      } catch (error) {
        const e = toApiError(error);
        if (e.code !== "invalid" || e.field !== "paid_at" || !e.reason) throw error;
        payError = fieldMessage("paid_at", e.reason);
        return;
      }
      payOpen = false;
      announce(t.done, "ok");
    });

  const markPending = () =>
    run(async () => {
      onchange(await setPayment(doc.id, "pendiente", null));
      announce(t.done, "ok");
    });

  const toggleArchived = () =>
    run(async () => {
      onchange(await setArchived(doc.id, !doc.archived));
      announce(t.done, "ok");
    });

  const copy = (asKind: DocKind | null) =>
    run(async () => {
      const created = await duplicateDocument(doc.id, asKind);
      announce(t.copied, "ok");
      onopen(created.id);
    });

  const rectify = () =>
    run(async () => {
      if (!reason.trim()) {
        reasonError = fieldMessage("rectification_reason", "required");
        return;
      }
      const created = await rectifyDocument(doc.id, reason);
      rectifyOpen = false;
      announce(t.copied, "ok");
      onopen(created.id);
    });

  const savePdf = () =>
    run(async () => {
      const path = await exportPdf(doc.id);
      announce(t.pdfSaved.replace("{ruta}", path), "ok");
    });

  const savePdfWithTemplate = () =>
    run(async () => {
      const path = await exportPdf(doc.id, true);
      announce(t.pdfSaved.replace("{ruta}", path), "ok");
    });

  /** The filled Word template, or null (and a message) if it lacks data this document needs. */
  async function filledTemplate(): Promise<Uint8Array | null> {
    const hash = myTemplate?.tagged_blob;
    if (!hash) return null;
    const [{ fillTemplate, footerOf, prepareTemplate }, settings, template] = await Promise.all([
      import("../../lib/export/template"),
      getInvoiceSettings(),
      readBlob(hash),
    ]);
    // Templates imported before their tags were kept: read them now.
    const gaps = myTemplate && gapsMessage(myTemplate, myTemplate.tags ?? prepareTemplate(template).tags);
    if (gaps) {
      announce(gaps, "error");
      return null;
    }
    return fillTemplate(template, doc, { footer: footerOf(doc, settings.footer_note) });
  }

  const saveExactPdf = () =>
    run(async () => {
      const filled = await filledTemplate();
      if (!filled) return;
      announce(t.exactPdfWorking, "ok");
      const { liberationOnly } = await import("../../lib/export/templateLook");
      const path = await exportExactPdf(doc.id, liberationOnly(filled));
      announce(t.pdfSaved.replace("{ruta}", path), "ok");
    });

  const saveFile = () =>
    run(async () => {
      announce(t.fileSaved.replace("{ruta}", await exportDocumentFile(doc.id)), "ok");
    });

  const saveWord = () =>
    run(async () => {
      const logoHash = doc.issuer?.logo_blob;
      const [{ buildDocx }, settings, style, logo] = await Promise.all([
        import("../../lib/export/docx"),
        getInvoiceSettings(),
        getStyle(),
        logoHash ? readBlob(logoHash).catch(() => undefined) : undefined,
      ]);
      // Issued documents print the footer frozen with them.
      const footer = doc.footer_text ?? settings.footer_note;
      const bytes = await buildDocx(doc, { footer, logo, style });
      const path = await exportDocx(doc.id, bytes);
      announce(t.wordSaved.replace("{ruta}", path), "ok");
    });

  const saveWithTemplate = () =>
    run(async () => {
      const bytes = await filledTemplate();
      if (!bytes) return;
      const path = await exportDocx(doc.id, bytes, true);
      announce(t.wordSaved.replace("{ruta}", path), "ok");
    });

  function quantity(line: Line): string {
    return `${formatMilli(line.quantity_milli)} ${f.units[line.unit]}`;
  }
</script>

<h2 tabindex="-1">{documentName(doc)}</h2>
{#if fiscal}<p class="locked">{t.locked}</p>{/if}
{#if doc.rectified_by}
  <p><strong>{es.facturas.states.rectificada.replace("{n}", doc.rectified_by)}.</strong></p>
{/if}
{#if overdue}
  <p class="overdue-note"><span aria-hidden="true">⚠</span> <strong>{es.facturas.filters.overdueBadge}.</strong> {t.overdueNote}</p>
{/if}
{#if doc.payment_status === "pagada" && doc.paid_at}
  <p>{t.paidOn.replace("{d}", displayDate(doc.paid_at))}</p>
{/if}

<div class="parties">
  <section aria-labelledby="view-issuer">
    <h3 id="view-issuer">{t.issuer}</h3>
    {#if doc.issuer}
      <p>
        <strong>{doc.issuer.legal_name}</strong><br />
        NIF {doc.issuer.nif}<br />
        {doc.issuer.address}<br />
        {doc.issuer.postal_code}
        {doc.issuer.city}
      </p>
    {/if}
  </section>
  <section aria-labelledby="view-client">
    <h3 id="view-client">{t.client}</h3>
    {#if doc.client}
      <p>
        <strong>{doc.client.name}</strong><br />
        {#if doc.client.nif}NIF {doc.client.nif}<br />{/if}
        {doc.client.address}<br />
        {doc.client.postal_code}
        {doc.client.city}
      </p>
    {/if}
  </section>
</div>

<section aria-labelledby="view-dates">
  <h3 id="view-dates">{t.dates}</h3>
  <dl class="pairs">
    <dt>{t.issueDate}</dt>
    <dd>{displayDate(doc.issue_date)}</dd>
    {#if doc.operation_date}
      <dt>{t.operationDate}</dt>
      <dd>{displayDate(doc.operation_date)}</dd>
    {/if}
    {#if doc.due_date}
      <dt>{t.dueDate}</dt>
      <dd>{displayDate(doc.due_date)}</dd>
    {/if}
  </dl>
</section>

<section>
  <h3>{t.lines}</h3>
  <Table caption={t.lines} hideCaption {columns} {rows}>
    {#snippet cell(line, column)}
      {#if column.key === "description"}
        {line.description}
      {:else if column.key === "quantity"}
        {quantity(line)}
      {:else if column.key === "price"}
        {formatEuros(line.unit_price_cents)}
      {:else}
        {formatEuros(line.amount_cents)}
      {/if}
    {/snippet}
  </Table>
  <dl class="pairs totals">
    <dt>{f.form.base}</dt>
    <dd>{formatEuros(doc.base_cents)}</dd>
    <dt>
      {doc.iva_mode === "isp"
        ? f.form.ivaAmountIsp
        : f.form.ivaAmount.replace("{p}", formatPercent(doc.iva_bp))}
    </dt>
    <dd>{formatEuros(doc.iva_cents)}</dd>
    {#if doc.irpf_bp > 0}
      <dt>{f.form.irpfAmount.replace("{p}", formatPercent(doc.irpf_bp))}</dt>
      <dd>−{formatEuros(doc.irpf_cents)}</dd>
    {/if}
    <dt class="total">{f.form.total}</dt>
    <dd class="total">{formatEuros(doc.total_cents)}</dd>
  </dl>
</section>

{#if doc.legal_text || doc.notes}
  <section aria-labelledby="view-legal">
    <h3 id="view-legal">{t.legal}</h3>
    {#each [doc.legal_text, doc.notes].filter(Boolean).join("\n").split("\n") as text, i (i)}
      <p>{text}</p>
    {/each}
  </section>
{/if}

<section aria-labelledby="view-actions">
  <h3 id="view-actions">{t.actions}</h3>
  <div class="actions">
    <Button variant="primary" {busy} onclick={savePdf}>{t.savePdf}</Button>
    <Button {busy} onclick={saveWord}>{t.saveWord}</Button>
    {#if myTemplate && !templateGaps}
      <Button {busy} aria-describedby="view-template-note" onclick={saveWithTemplate}>
        {t.saveWithTemplate}
      </Button>
    {/if}
    {#if myTemplate}
      <!-- opendocx's own layout: it shows every datum whatever the Word file lacks. -->
      <Button {busy} aria-describedby="view-pdf-template-note" onclick={savePdfWithTemplate}>
        {t.savePdfTemplate}
      </Button>
    {/if}
    {#if myTemplate && !templateGaps && exactPdf}
      <Button {busy} aria-describedby="view-exact-pdf-note" onclick={saveExactPdf}>{t.saveExactPdf}</Button>
    {/if}
    <Button {busy} onclick={saveFile}>{t.saveFile}</Button>
    <Button {busy} onclick={() => run(openOutputFolder)}>{t.openFolder}</Button>
    {#if doc.kind === "factura"}
      {#if doc.payment_status === "pagada"}
        <Button {busy} onclick={markPending}>{t.markPending}</Button>
      {:else}
        <Button {busy} onclick={askPayment}>{t.markPaid}</Button>
      {/if}
      <Button {busy} onclick={() => copy(null)}>{t.duplicate}</Button>
      <Button {busy} onclick={() => ((rectifyOpen = true), (reasonError = null))}>{t.rectify}</Button>
    {:else if doc.kind !== "rectificativa"}
      <Button {busy} onclick={() => copy("factura")}>{t.toInvoice}</Button>
      <Button {busy} onclick={onedit}>{t.edit}</Button>
      <Button {busy} onclick={() => copy(null)}>{t.duplicate}</Button>
    {/if}
    <Button {busy} onclick={toggleArchived}>{doc.archived ? t.unarchive : t.archive}</Button>
  </div>
  {#if templateGaps}
    <p class="overdue-note"><span aria-hidden="true">⚠</span> {templateGaps}</p>
  {:else if myTemplate}
    <p id="view-template-note" class="muted">{t.templateNote.replace("{nombre}", myTemplate.name)}</p>
  {/if}
  {#if myTemplate}
    <p id="view-pdf-template-note" class="muted">{t.pdfTemplateNote}</p>
  {/if}
  {#if myTemplate && !templateGaps && exactPdf}
    <p id="view-exact-pdf-note" class="muted">{t.exactPdfNote}</p>
  {/if}
</section>

<Dialog bind:open={payOpen} title={t.payTitle}>
  <Field
    label={t.payDate}
    hint={t.payHint}
    type="date"
    min={doc.issue_date ?? undefined}
    max={todayIso()}
    required
    bind:value={payDate}
    error={payError}
  />
  {#snippet actions()}
    <Button variant="primary" {busy} onclick={markPaid}>{t.payConfirm}</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={rectifyOpen} title={t.rectify}>
  {#if doc.rectified_by}
    <p class="overdue-note">
      <span aria-hidden="true">⚠</span>
      {t.alreadyRectified.replace("{n}", doc.rectified_by)}
    </p>
  {/if}
  <p>{t.rectifyHelp}</p>
  <Field
    label={f.form.reason}
    multiline
    required
    bind:value={reason}
    error={reasonError}
  />
  {#snippet actions()}
    <Button variant="primary" {busy} onclick={rectify}>{t.rectifyCreate}</Button>
  {/snippet}
</Dialog>

<style>
  section {
    margin-bottom: var(--space-4);
  }
  .overdue-note {
    font-size: 1.125rem;
    color: var(--warn);
  }
  .locked {
    font-weight: 600;
  }
  .parties {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-5);
  }
  .pairs {
    display: grid;
    grid-template-columns: auto auto;
    justify-content: start;
    gap: var(--space-1) var(--space-4);
    margin: 0;
  }
  .pairs dt {
    font-weight: 600;
  }
  .pairs dd {
    margin: 0;
  }
  .totals {
    margin-top: var(--space-3);
    font-size: 1.25rem;
  }
  .totals dd {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .totals .total {
    font-weight: 700;
    font-size: 1.5rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
