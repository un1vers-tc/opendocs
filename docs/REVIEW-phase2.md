# Review — Phase 2 (Word templates, payments, report, GDPR rights)

Scope: `git diff 1fa58c2..6ed0f34`, Phase 2 tasks 2.1, 2.2/2.3/2.5, 2.8, 2.9, 2.10 only:
`crates/core/src/{settings,model,templates,privacy}.rs`, `crates/export/{src/pdf.rs,src/xlsx.rs,typst/factura.typ}`,
`src-tauri/src/{files,templates,commands,lib}.rs`, `src/lib/export/{docx,template,exampleTemplate}.ts`,
`src/features/facturas/{TemplateList,DocumentView,DocumentList,DocumentTable,FacturasHome,QuarterReport,ClientList,labels}`,
`src/features/ajustes/{StyleSettings,PrivacySettings}.svelte`, `docs/{PLANTILLAS,PRIVACIDAD}.md`, `THIRD_PARTY_LICENSES.md`.
Not reviewed: Phase 1 fixes in the range (covered by REVIEW-phase1) and later commits `8dae55a..fbd0f36` (Phase 1 L2/L11/L13).
Tests not re-run here (main session keeps them green); every finding below comes from reading the code.

Result: **0 BLOCKER · 2 HIGH · 6 MEDIUM · 14 LOW.** Fix H1, H2 and M1–M4 before Phase 2 closes. M5, M6 and the LOWs are small.

## BLOCKER

None.

## HIGH

**H1 — «Guardar con mi plantilla» makes invoices that lack mandatory data, without warning** · `crates/core/src/templates.rs:247-288`, `src/features/facturas/DocumentView.svelte:65-75,170-182,288-292`, `src/features/facturas/TemplateList.svelte:217-233`
The missing-tags report is computed once, shown once at import, and never stored. A template without `{cliente_nif}`
or `{texto_legal}` still becomes «Se usa al guardar». Every invoice saved with it then lacks the client's NIF, or the
reverse-charge legend (RD 1619/2012 art. 6.1.d and 6.1.m). The non-technical user gets no warning when saving.
Fix: (1) Migration 003: `ALTER TABLE templates ADD COLUMN tags_json TEXT`. Store the `tags` in `import_docx` and
add `missing: Vec<String>` to `Template`, computed with `check_tags`.
(2) In DocumentView, for `factura`/`rectificativa`, compute what this document needs. Always: `numero, fecha, emisor_*, cliente_nombre/nif/direccion/poblacion,
lineas`+line tags`, base, iva_porcentaje, iva, total`. Also `irpf` when `irpf_bp > 0`, `fecha_operacion` when it differs from the issue date,
and `texto_legal` when `legal_text` is not empty. If any of these is missing, replace the button with a message:
«Tu plantilla «X» no muestra: el NIF del cliente, … Usa «Guardar Word» o corrige la plantilla.» It also needs a link to «Plantillas de Word».
(3) In the template list, show «⚠ Le faltan datos» as text next to the template. Test: a template without
`{cliente_nif}` produces no file for an issued invoice.

**H2 — Erasing a client is incomplete: hidden copies of their data remain** · `crates/core/src/clients.rs:143-151`, `crates/core/src/privacy.rs:57-63`, `crates/core/src/documents.rs:747-755`, `src/features/facturas/ClientList.svelte:165-175`
(a) «Borrar cliente» only sets `deleted = 1`. Name, NIF, address, e-mail, phone and notes stay in the row. The user can never
see that row again, cannot erase it with the GDPR action, and «Exportar todos mis datos» leaves it out (`privacy.rs:105`).
(b) `erase_client` skips deleted drafts (`AND deleted = 0`), so their `client_snapshot_json` survives.
(c) «Duplicar» on an issued invoice of an erased client copies the retained snapshot into a new draft
(`refresh_client` keeps it when the client is erased). This brings the data back outside the art. 17.3.b exception.
Fix: (a) make `delete_client` anonymise the row the same way as erasure (share one `anonymise_client(tx, id)` helper), then
set `deleted = 1`. Keep one button, «Borrar cliente», with the retention warning. Remove the second danger button.
(b) drop `deleted = 0` from the select at `privacy.rs:59`.
(c) in `duplicate`, if the source client has `erased_at`, set `doc.client_id = None; doc.client = None`.
Tests: a deleted client row has `nif IS NULL`; a deleted draft is cleared; duplicating an erased client's invoice gives a draft with no client.

## MEDIUM

**M1 — Untrusted .docx/.dotx: external links and active content pass through to the user's invoices** · `src/lib/export/template.ts:148-164,254-259`
Only macro content types are refused. Some downloaded "invoice templates" contain an external `attachedTemplate`
(remote template injection), remote images (`TargetMode="External"`), OLE/ActiveX parts or `DDEAUTO`/`INCLUDETEXT` fields.
opendocx re-saves the file locally. The copy loses the download mark (Mark-of-the-Web), so Word opens it outside Protected View and the file can
contact the Internet whenever the user or the client opens it. That conflicts with the "no network" promise in PRIVACIDAD.md.
Fix: add `checkPackage(zip)` to `prepareTemplate`, with a new problem code `external`. It refuses
any `*.rels` relationship with `TargetMode="External"` unless its type ends in `/hyperlink`, refuses parts under
`word/activeX/`, `word/vbaProject.bin`, `*.bin` OLE embeddings and `altChunk`, and refuses `w:instrText` that contains `DDE` or `INCLUDE`.
Message: «Esta plantilla carga contenido de Internet o tiene partes activas. Ábrela en Word, quita los vínculos externos y guárdala como .docx.»
Test with an invented fixture that has an external `attachedTemplate`. (Checked and fine: no expression engine, so no code injection.
`parser` uses `Object.hasOwn`, so `{constructor}`/`{__proto__}` stay empty. Values are XML-escaped. xmldom does not resolve external entities. CSP blocks fetches.)

**M2 — Quotes and delivery notes can come out titled «Factura»** · `crates/core/src/templates.rs:71-90`, `src/features/facturas/DocumentView.svelte:288`
The button is offered for every non-draft kind, and `{tipo}` is not required. If an invoice template has «FACTURA» typed into it,
quotes and delivery notes print with that title. A rectificativa then does not state on its face that it is a corrective invoice (art. 15).
Fix: add `"tipo"` to `REQUIRED_TAGS` and to the list in `docs/PLANTILLAS.md:96-103`. With H1's stored tags, hide the button for
`presupuesto`/`albaran`/`rectificativa` when the template has no `{tipo}`.

**M3 — Erased data stays on disk** · `crates/core/src/db.rs:59-73,187-206`, `src/lib/i18n/es.ts:223`
After the UPDATE, the old values remain in free SQLite pages and in the WAL. They also remain in up to 3 pre-migration snapshots
(`*.snapshot-N`; every user who updated through migration 002 has one). The warning mentions only "copias de seguridad antiguas".
Fix: `PRAGMA secure_delete = ON` in `Db::open`, and `PRAGMA wal_checkpoint(TRUNCATE)` after `erase_client`. Also apply the same two
anonymising UPDATEs to each snapshot file through a plain `rusqlite::Connection`; the columns exist since v1.
If that is skipped, name the automatic copies in the warning and in PRIVACIDAD.md.

**M4 — «Exportar todos mis datos» writes into the Google Drive folder without saying so** · `src-tauri/src/files.rs:318-331`, `src/features/ajustes/PrivacySettings.svelte:27-31`, `src/lib/i18n/es.ts:527-530`
The export goes to the output folder. When Drive for desktop is found, that folder is in Drive by default, so every client's
data is uploaded unencrypted to Google. The text says only «en la carpeta de los documentos».
Fix: ask for the destination with the folder dialog, starting in Documents and never in Drive (the same `blocking_pick_folder` used by
`choose_output_folder`). If the chosen folder is under a detected Drive root, show «Esta carpeta se sincroniza con Google: tus datos y
los de tus clientes se subirán a Google Drive» and ask for confirmation.

**M5 — Cancelled invoices show as overdue for ever** · `src/features/facturas/labels.ts:16-27`, `FacturasHome.svelte:38-42`, `DocumentView.svelte:62`
`isOverdue` ignores `rectified_by`. An invoice cancelled with «Anular factura» stays «Pendiente · Vencida» and counts in the home
«N facturas vencidas» button, which pushes the user to chase money the client does not owe.
Fix: add `&& !doc.rectified_by` to `isOverdue`. Have `documents::get` return `rectified_by` too (the same query the list uses), so the view
agrees. Test: an issued invoice with an issued rectificativa is not overdue.

**M6 — Accessible names do not contain the visible text (WCAG 2.5.3, level A)** · `src/features/facturas/TemplateList.svelte:248,254`, `src/lib/i18n/es.ts:266-270`
The visible «Usar esta» is named «Usar «X» al guardar», and «Guardar .dotx» is named «Guardar «X» como plantilla de Word (.dotx)».
Voice-control users who say the visible words get no match.
Fix: start the name with the visible text, e.g. `useThisLabel: "Usar esta: «{nombre}»"` and `saveDotxLabel: "Guardar .dotx: «{nombre}»"`.
«Borrar «X»» already passes.

## LOW

- **L1** The example template prints the reason twice, because `{texto_legal}` already ends with «Motivo: …» (`exampleTemplate.ts:133-136`). Remove the `{#motivo_rectificacion}` block, or document that `{motivo_rectificacion}` is for templates that leave out `{texto_legal}`.
- **L2** There is no limit on the inflated size of a template. A 20 MiB "zip bomb" can exhaust WebView memory, especially on Android (`template.ts:148-154`). Refuse packages with a total `uncompressedSize` over 100 MiB or more than 2 000 entries. Also refuse `{@…}` raw-XML tags: they insert data as XML, so a client name with `&` or `<` corrupts the file.
- **L3** The payment date can be in the future (`documents.rs:697-712`, `DocumentView.svelte:316-325`). Add `max={todayIso()}`, and in the core pass `today` and refuse with `after_today`.
- **L4** In the template delete dialog, the first focusable control is «Sí, borrar», which the native `<dialog>` focuses, so Enter deletes (`TemplateList.svelte:289-294`). Put `autofocus` on «No» (as in REVIEW-phase1 M6). The row «Borrar» button has no `{busy}` (line 257).
- **L5** In the xlsx, «IRPF» is positive while Total = Base + IVA − IRPF. Rename the column to «Retención IRPF» and add «Tipo de IVA» (21 %, 10 %, «ISP»), so the gestor can split the bases for modelo 303. Rectificativas always show «Pendiente»; show «—» instead (`xlsx.rs:18-28,185-189`).
- **L6** The accent colour error «no tiene un formato válido» gives no fix (WCAG 3.3.3). Use «Escribe el color como #1D4ED8 o elígelo con el selector» and give the same format in the hint (`es.ts:471,589`). Focus the field on error (`StyleSettings.svelte:44-47,57-59`).
- **L7** Filled templates keep the template author in `docProps/core.xml` (`creator`, `lastModifiedBy`). Set both to the issuer name, as the built-in .docx does (`template.ts:266-277`). If `styles.xml` has no `w:lang`, add `es-ES` to `docDefaults` (WCAG 3.1.1).
- **L8** `dotx_file_name` allows Windows device names («CON», «NUL», «COM1»…) and overwrites an existing .dotx without asking (`templates.rs:336-347`). When the name matches a device name, add « (plantilla)» to it; add « (2)» when the file exists.
- **L9** The font notice names only Liberation Sans, but Liberation Serif is bundled now (`scripts/licenses.mjs:182`, `crates/export/fonts/OFL.txt:1`). Write "Liberation Sans and Liberation Serif 2.x". The copyright holders are the same.
- **L10** `docs/PLANTILLAS.md:75` tells users to title the column «Precio». Use «Precio unitario (sin IVA)» (REVIEW-phase1 L3).
- **L11** `export_all` leaves out imported templates, the style and the series starts, and it saves the logo as `blobs/<hash>` with no extension (`privacy.rs:120-147`). Add `templates` plus their blobs and `style`, and name files `logo-<hash8>.png`. If folders `-2`…`-99` all exist, the loop ends on an existing folder and overwrites it (`files.rs:322-327`). Return an error instead.
- **L12** Erasure clears draft rectificativas too. They can then no longer be issued (the client is required, and the erased client cannot be picked again), although art. 15 may still oblige the rectification. Skip `kind = 'rectificativa'` drafts in `privacy.rs:59`, or re-copy the original's snapshot in `issue`. Client data typed in draft notes or line descriptions stays: say so in the warning.
- **L13** `settings::style` returns the stored value without checking it. An invalid accent (a future sync, a manual edit) makes `rgb(d.accent)` fail, and then every PDF fails (`settings.rs:203-205`, `factura.typ:7`). Fall back to `DocumentStyle::default()` when `contrast_on_white` is `None` or below 4.5.
- **L14** PLAN §7 says portability is a ZIP; the code writes a folder. The architect will align PLAN §7 at the next plan update. No code change. — **Closed** at the Phase 3 review (PLAN §7 now describes the folder).

## Legal checks (docs/COMPLIANCE.md)

- **RD 1619/2012:** The PDF, the built-in .docx and the example template carry every field. Imported templates do not: see H1 and M2.
  The issued snapshot is used for filling, with the issuer, client, legal text and footer frozen (`footerOf`). The report takes only issued
  `factura` + `rectificativa` by issue date, archived ones included, with rectificativas keeping their negative sign. ✔
- **Immutability:** payment, archive and erasure touch only allowed columns. The issued-invoice triggers still guard everything else, and erasure filters issued fiscal rows explicitly. ✔
- **Verifactu:** I scanned all Phase 2 strings and docs. There is no «certificado/homologado/garantizado/Verifactu» claim, and PLANTILLAS.md repeats the notice. ✔
- **GDPR:** the new commands all go through `open_db`, so the lock applies. The erasure audit entry has no personal data. The retention warning is present (4 / 6 years, gestor).
  Gaps: H2, M3, M4. The xlsx and the template-filled .docx contain client data by design and go only to the output folder. ✔
- **Licences:** docxtemplater (MIT), pizzip (MIT OR GPL-3.0), @xmldom/xmldom (MIT), pako (MIT AND Zlib), rust_xlsxwriter (MIT OR Apache-2.0),
  zip 9 (MIT), zopfli (Apache-2.0), Liberation Serif (OFL-1.1): all GPL-3.0-compatible and listed. Notice wording: L9. ✔
- **Repository:** the test data is invented (`B00000000`, `00000000T`, `ana@example.com`); the only IBAN is the published sample `ES9121000418450200051332`. ✔

## WCAG 2.2 AA checklist (new screens)

| Check | Result |
|---|---|
| Keyboard (2.1.1/2.1.2) | Native buttons, radios, select and `<dialog>`; no traps. ✔ |
| Focus (2.4.3/2.4.7/2.4.11) | Import result heading and first wrong field get focus; client erasure focuses «No». Template delete: L4. |
| Labels / names (1.3.1, 4.1.2, 2.5.3) | Every field labelled; fieldset + legend for quarter, font and logo choices. Label-in-name: M6. |
| Status messages (4.1.3) | `announce()` for saves, exports, import, erasure; count line has `role="status"`. ✔ |
| Contrast (1.4.3/1.4.11) | `--warn` tested in both themes; PDF/.docx accent must reach 4.5:1 on white (core check + test). ✔ |
| Not colour alone (1.4.1) | Paid ✔, pending ⏳, overdue ⚠ icons plus words (fixes REVIEW-phase1 L9). ✔ |
| Target size (2.5.8) | Facturas buttons 3.5 rem; quarter radios inside `--target` labels; colour picker 44 px. ✔ |
| Errors (3.3.1/3.3.3) | Inline, plain Spanish, with a fix for template, payment and erasure problems. Accent format: L6. |
| Reduced motion (2.3.3) | No new animation. ✔ |
| Documents | PDF tagged, with headings in the accent colour; xlsx has title, header row, frozen header and repeated print rows; the example template has Heading 1/2 and a header row. Imported templates depend on the user's file (PLANTILLAS.md explains the header row); language: L7. |

## Phase 2 "Done when" and tasks

- **Not built:** 2.4 (assisted mapping), 2.6 (`.opendocx.json`) and 2.7 (PDF for imported templates). Build them, or move them in PLAN.md, before closing.
- **Manual runs not recorded in PROGRESO.md:** the invented template filled and opened in LibreOffice; the .dotx opening as a template; the report opening in Calc.
