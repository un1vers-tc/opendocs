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
    exportXlsx,
    getInvoiceSettings,
    getStyle,
    rectifyDocument,
    setArchived,
    setPayment,
  } from "../../lib/api/facturas";
  import { readBlob } from "../../lib/api/files";
  import { exactPdfAvailable, exportDocumentFile, exportExactPdf } from "../../lib/api/portable";
  import { savedMessage, shareSavedFile } from "../../lib/api/saved";
  import { isPhone } from "../../lib/api/sync";
  import { listTemplates, type Template } from "../../lib/api/templates";
  import { documentMessage, type Purpose } from "../../lib/api/tools";
  import type { DocKind, Document, Line } from "../../lib/api/types";
  import { displayDate, todayIso } from "../../lib/dates";
  import { es } from "../../lib/i18n/es";
  import { formatEuros } from "../../lib/money";
  import { formatMilli, formatPercent } from "../../lib/numbers";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import SavedFile from "../../lib/ui/SavedFile.svelte";
  import Table, { type Column } from "../../lib/ui/Table.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import KindMark from "./KindMark.svelte";
  import StateChip from "./StateChip.svelte";
  import { documentName, documentState, isOverdue } from "./labels";
  import SendDialog from "./SendDialog.svelte";
  import { missingFor } from "../../lib/export/templateNeeds";

  interface Props {
    doc: Document;
    /** The document changed (payment, archive). */
    onchange: (doc: Document) => void;
    /** Another document was created and should be opened. */
    onopen: (id: string) => void;
    /** Quotes and delivery notes can still be edited. */
    onedit: () => void;
    /** Opens «Juntar albaranes». */
    onnotes?: () => void;
    phone?: boolean;
  }

  let { doc, onchange, onopen, onedit, onnotes, phone = isPhone() }: Props = $props();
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
  /** The file saved last, shown next to the buttons that saved it. */
  let saved = $state<{ path: string; at: "main" | "formats" } | null>(null);
  let againOpen = $state(false);
  let sendOpen = $state(false);
  let purpose = $state<Purpose>("send");
  /** «2026-014», or words for a draft. */
  const invoiceName = $derived(
    doc.invoiced_in ? (doc.invoiced_in.display_number ?? t.invoicedDraft) : null,
  );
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

  /** Shows the saved file with its buttons, and announces it. */
  function done(path: string, text: string, at: "main" | "formats" = "formats"): void {
    saved = { path, at };
    announce(savedMessage(text, path, phone), "ok");
  }

  const savePdf = () =>
    run(async () => {
      const path = await exportPdf(doc.id);
      done(path, t.pdfSaved, "main");
      if (!phone) return;
      // The PDF goes even if the text cannot be written.
      const text = await documentMessage(doc.id, "send").catch(() => null);
      await shareSavedFile(path, text?.body);
    });

  const saveXlsx = () => run(async () => done(await exportXlsx(doc.id), t.xlsxSaved));

  function write(what: Purpose): void {
    purpose = what;
    sendOpen = true;
  }

  /** A quote or delivery note already invoiced: ask before invoicing it again. */
  function toInvoice(): void {
    if (doc.invoiced_in) againOpen = true;
    else void copy("factura");
  }

  const savePdfWithTemplate = () =>
    run(async () => done(await exportPdf(doc.id, true), t.pdfSaved));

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
      done(await exportExactPdf(doc.id, liberationOnly(filled)), t.pdfSaved);
    });

  const saveFile = () =>
    run(async () => done(await exportDocumentFile(doc.id), t.fileSaved));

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
      done(await exportDocx(doc.id, bytes), t.wordSaved);
    });

  const saveWithTemplate = () =>
    run(async () => {
      const bytes = await filledTemplate();
      if (!bytes) return;
      done(await exportDocx(doc.id, bytes, true), t.wordSaved);
    });

  function quantity(line: Line): string {
    return `${formatMilli(line.quantity_milli)} ${f.units[line.unit]}`;
  }
</script>

<div class="heading">
  <KindMark kind={doc.kind} big />
  <h2 tabindex="-1">{documentName(doc)}</h2>
  <p class="summary">
    <strong class="amount">{formatEuros(doc.total_cents)}</strong>
    <StateChip {doc} />
  </p>
</div>
{#if overdue}
  <p class="note-warn"><Icon name="warn" /> <span><strong>{es.facturas.filters.overdueBadge}.</strong> {t.overdueNote}</span></p>
{/if}
{#if doc.payment_status === "pagada" && doc.paid_at}
  <p>{t.paidOn.replace("{d}", displayDate(doc.paid_at))}</p>
{/if}
{#if invoiceName}
  <p>{t.invoicedIn.replace("{n}", invoiceName)}</p>
{/if}

<!-- What is done with nearly every document comes first, without scrolling. -->
<div class="actions main-actions">
  <Button variant="primary" icon={phone ? "send" : "save"} big {busy} aria-describedby={phone ? "view-send-note" : undefined} onclick={savePdf}>
    {phone ? t.sendPdf : t.savePdf}
  </Button>
  {#if !phone}<Button icon="send" {busy} onclick={() => write("send")}>{t.send}</Button>{/if}
  {#if doc.kind === "factura"}
    {#if doc.payment_status === "pagada"}
      <Button icon="undo" {busy} onclick={markPending}>{t.markPending}</Button>
    {:else}
      <Button icon="money" {busy} onclick={askPayment}>{t.markPaid}</Button>
      {#if !doc.rectified_by}<Button icon="remind" {busy} onclick={() => write("reminder")}>{t.remind}</Button>{/if}
    {/if}
  {:else if doc.kind !== "rectificativa"}
    {#if doc.invoiced_in}
      {@const invoice = doc.invoiced_in}
      <Button icon="invoice" {busy} onclick={() => onopen(invoice.id)}>{t.openInvoice}</Button>
    {:else}
      <Button icon="invoice" {busy} onclick={toInvoice}>{t.toInvoice}</Button>
      {#if doc.kind === "albaran" && onnotes}
        <Button {busy} onclick={onnotes}>{t.joinNotes}</Button>
      {/if}
    {/if}
    <Button icon="edit" {busy} onclick={onedit}>{t.edit}</Button>
  {/if}
</div>
{#if phone}<p id="view-send-note" class="muted">{t.sendPdfHint}</p>{/if}
{#if saved?.at === "main"}<SavedFile path={saved.path} {phone} />{/if}
{#if fiscal}<p class="locked">{t.locked}</p>{/if}

<div class="sheet paper {doc.kind}">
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
  <Table caption={t.lines} hideCaption plain {columns} {rows}>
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

</div>

<section class="sheet" aria-labelledby="view-formats">
  <h3 id="view-formats">{t.formats}</h3>
  <div class="actions">
    <Button icon="doc" {busy} onclick={saveWord}>{t.saveWord}</Button>
    <Button icon="sheet" {busy} onclick={saveXlsx}>{t.saveXlsx}</Button>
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
  </div>
  {#if saved?.at === "formats"}<SavedFile path={saved.path} {phone} />{/if}
  {#if templateGaps}
    <p class="note-warn"><Icon name="warn" /> <span>{templateGaps}</span></p>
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

<section class="sheet" aria-labelledby="view-more">
  <h3 id="view-more">{t.more}</h3>
  <div class="actions">
    {#if doc.kind !== "rectificativa"}
      <Button icon="copy" {busy} onclick={() => copy(null)}>{t.duplicate}</Button>
    {/if}
    {#if doc.kind === "factura"}
      <Button {busy} onclick={() => ((rectifyOpen = true), (reasonError = null))}>{t.rectify}</Button>
    {/if}
    {#if doc.invoiced_in}
      <Button {busy} onclick={toInvoice}>{t.toInvoice}</Button>
    {/if}
    <Button icon="archive" {busy} onclick={toggleArchived}>{doc.archived ? t.unarchive : t.archive}</Button>
  </div>
</section>

<SendDialog bind:open={sendOpen} id={doc.id} {purpose} {phone} />

<Dialog bind:open={againOpen} title={t.invoiceAgainTitle}>
  <p>{t.invoiceAgain.replace("{n}", invoiceName ?? "")}</p>
  {#snippet actions()}
    <Button variant="primary" {busy} onclick={() => ((againOpen = false), void copy("factura"))}>
      {t.invoiceAgainYes}
    </Button>
  {/snippet}
</Dialog>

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
    <p class="note-warn">
      <Icon name="warn" />
      <span>{t.alreadyRectified.replace("{n}", doc.rectified_by)}</span>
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
  .heading {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin-bottom: var(--space-3);
  }
  .heading > * {
    margin: 0;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
  }
  .amount {
    font-size: 2.25rem;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.15;
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 52rem) {
    .heading {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .summary {
      grid-column: 1 / -1;
    }
  }
  .main-actions {
    margin-bottom: var(--space-3);
  }
  .locked {
    color: var(--text-muted);
  }
  /* The document as it is on paper, with the colour of its kind at the top. */
  .paper {
    padding: var(--space-4) clamp(var(--space-3), 4vw, var(--space-5));
    border-top: 0.375rem solid var(--primary);
  }
  .paper.presupuesto {
    border-top-color: var(--quote);
  }
  .paper.albaran {
    border-top-color: var(--note);
  }
  .paper.rectificativa {
    border-top-color: var(--corrective);
  }
  .paper section {
    margin-bottom: var(--space-4);
  }
  .paper section:last-child {
    margin-bottom: 0;
  }
  .paper h3 {
    margin-bottom: var(--space-1);
    color: var(--text-muted);
    font-size: 1rem;
    font-weight: 600;
    letter-spacing: 0;
  }
  .parties {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    gap: 0 var(--space-5);
  }
  .parties p {
    margin: 0;
  }
  .pairs {
    display: grid;
    grid-template-columns: auto auto;
    justify-content: start;
    gap: var(--space-1) var(--space-4);
    margin: 0;
  }
  .pairs dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .totals {
    justify-content: end;
    margin-top: var(--space-3);
    font-size: 1.125rem;
  }
  .totals dd {
    text-align: right;
  }
  .totals .total {
    padding-top: var(--space-2);
    font-weight: 800;
    font-size: 1.5rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
