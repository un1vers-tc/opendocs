# Review — Phase 1 (invoices on the PC)

Scope: `git diff 39cad98^ HEAD` (39cad98 … 3f99e12): `crates/core/src/{documents,numbering,lock,blobs,audit,settings}.rs`,
`crates/core/src/migrations/001_init.sql` (triggers), `crates/export/{src,typst,tests}`, `src-tauri/src/{commands,files,lock,lib}.rs`,
`src/features/{facturas,ajustes}`, `src/app`, `src/lib`, README/PRIVACIDAD/COMPLIANCE.
Already green (main session, not re-run): `cargo test --workspace`, clippy `-D warnings`, `pnpm test` (265), `pnpm check`.
Re-run here: `pnpm licenses:check` → OK (112 npm, 656 crates); the generated file did not change.
Verified here: SQLite `INSERT OR REPLACE` gets past the `BEFORE DELETE` triggers unless `recursive_triggers` is on (H2).

Result: **0 BLOCKER · 2 HIGH · 6 MEDIUM · 13 LOW.** Fix H1, H2 and M1–M4 before Phase 1 closes. M5 and M6 are cheap and
can go in the same commit. Then run the Linux end-to-end check (see "Done when").

## BLOCKER

None.

## HIGH

**H1 — No way to continue an existing invoice series: risk of duplicate numbers** · `crates/core/src/numbering.rs:86`, `src/features/facturas/SetupWizard.svelte:78-96`
Every installation starts at `2026-001`. A contractor who already issued invoices this year with Word will issue a second
`2026-001`, `2026-002`… This breaks RD 1619/2012 art. 6.1.a (unique, correlative numbers within a series).
Fix: add `numbering::set_series_start(tx, series_code, year, last_number, last_issue_date)`. It is allowed only for the lease holder
and only while that counter has issued nothing. It inserts the `series_counters` row (forward-only trigger OK) and writes an
`audit_log` entry (`series_start`). In the wizard, ask: «¿Ya has hecho facturas este año fuera de opendocx? Número de la última y su fecha»
(optional). Repeat the question in Ajustes → Impuestos y facturas until the first invoice of the year is issued, and offer the same for `R`.
Test: seed 045 → next is `2026-046` and the date order holds; a second seed after an issue is refused.

**H2 — `INSERT OR REPLACE` skips the immutability triggers** · `crates/core/src/db.rs:66`
`recursive_triggers` is off, so REPLACE deletes the conflicting row without firing `documents_issued_no_delete` /
`documents_numbered_no_delete` / `audit_log_no_delete`. This also covers a new row that reuses an existing `(series_code, year, number)`.
No code uses REPLACE today. Sync (Phase 3) will upsert remote rows, and PLAN §7 promises "sync goes through the same triggers".
Fix: in `Db::init`, `conn.pragma_update(None, "recursive_triggers", "ON")?;`. Add to
`crates/core/tests/invoicing.rs:256` a raw `INSERT OR REPLACE` of an issued invoice, then one of a new id with an
issued number, then one on `audit_log`. All three must fail.

## MEDIUM

**M1 — PIN changed or removed without the current PIN** · `src-tauri/src/lock.rs:81-91`, `crates/core/src/lock.rs:148,163`, `src/features/ajustes/LockSettings.svelte:27-75`
Anyone with a moment at an unlocked app can remove the PIN, or set their own PIN, for later access.
Fix: when a PIN exists, `set_pin(current, new)` and `remove_pin(current)` verify `current` through the same throttled `attempt()`.
In the UI, add a «PIN actual» field (paste allowed, WCAG 3.3.8) and show the inline error «PIN incorrecto. Intentos que quedan: n».

**M2 — A corrective invoice can be dated before the invoice it corrects** · `crates/core/src/documents.rs:440-450`
Fix: in the `Rectificativa` branch of `issue_problems`, add `("issue_date", "before_original")` when `issue_date < original.issue_date`.
Add the es.ts `specific` message «La rectificativa no puede tener fecha anterior a la factura que corrige.» and a test.

**M3 — An ordinary invoice can be issued with a negative total** · `crates/core/src/documents.rs:412-420`
Negative lines (discounts) are fine. A negative *factura*, though, is a correction made without the art. 15 RD 1619 reference and reason.
Fix: `if doc.kind == DocKind::Factura && doc.total_cents < 0 { add("lines", "negative_total") }`. Message:
«Una factura no puede tener total negativo. Para devolver o anular, usa «Corregir o anular» en la factura original.» Add a test.

**M4 — The footer of an issued document is not frozen** · `src-tauri/src/files.rs:184`, `src/features/facturas/DocumentView.svelte:112-115`
PDF and .docx take `footer_note` from the current settings. A later re-export of an issued invoice therefore differs from the copy
that was sent, for example when the footer carries registry data. Art. 19 (keeping invoices) needs identical copies.
Fix: migration 002 adds `documents.footer_text`. Set it in `issue()` next to the issuer snapshot (`documents.rs:606`), add it to the
`documents_issued_no_update` column list and to `content_hash`. Export uses `doc.footer_text` once the document is issued.

**M5 — No test that the PDF carries every RD 1619 field** · `crates/export/tests/pdf.rs:90-119`, `crates/export/src/pdf.rs:376`
The test checks tags, `/Lang` and the title only. The text is compressed, so a missing field would go unnoticed.
Fix: add a unit test on `view()` (serialised JSON) for an issued invoice, an ISP invoice and a rectificativa. Assert: issuer
name, NIF and address; client name, NIF and address; number; date; operation date when it differs; description, quantity + unit,
unit price and amount of each line; base; `IVA (21 %)` and its amount; the IRPF line; the total; the ISP legend; and
«Rectifica la factura 2026-001 de fecha … Motivo: …». Also assert `/Lang (es)` exactly.

**M6 — Keyboard focus is lost when a delete is confirmed** · `src/features/facturas/DocumentForm.svelte:544-554`, `ClientList.svelte:127-133`, `CatalogueList.svelte:196-202`
The focused «Borrar …» button is removed from the page. In DocumentForm (no dialog) focus falls back to `<body>`, so Tab starts
again at the top of a long form. This fails WCAG 2.4.3.
Fix: after `confirming = true`, `await tick()` and focus «No, conservar» (the safe choice). After «No», focus «Borrar …» again.

## LOW

- **L1** `payment_terms_days` is saved but never used (`crates/core/src/settings.rs:174`), even though the Ajustes hint says it proposes the due date. Fill `due_date = issue_date + n` in `issue()` when it is empty (or in the form), or remove the hint.
- **L2** The list of issue problems (`DocumentForm.svelte:525-536`) is not linked to the fields. Make each item a button that focuses its field. When the client's NIF or address is missing, add «Editar cliente» next to the combobox so the user does not have to leave the form.
- **L3** The price label does not say "sin IVA" (art. 6.1.f), so a user could type prices with VAT included. Use «Precio por unidad, sin IVA (€)» (`es.ts:136`) and «Precio unitario (sin IVA)» in `factura.typ:64` and `docx.ts:66`. Also, the ISP total in the form and view reads «IVA (0 %)» (`DocumentForm.svelte:513`, `DocumentView.svelte:192`) while the PDF says «IVA (inversión del sujeto pasivo)». Use the PDF wording.
- **L4** Gaps from folding 1.15/1.16. The original invoice's view does not show «Rectificada por R-…» (`DocumentView.svelte:125-129`; only the list has it), and the rectify dialog does not warn when a rectificativa already exists. PLAN §7 also asks for common reasons as choices and for «Crear una factura nueva a partir de esta» after a cancellation. Duplicar covers the second; add the reason choices.
- **L5** «Sacar del archivo» (`documents.rs:665`) is against PLAN §6 ("archived sticky true"). Un-archiving is harmless and useful, so the architect will change PLAN §6 to LWW for `archived` at the next plan update. No code change.
- **L6** For the client's address, issuing checks only `address` (`documents.rs:406`), while the issuer must also give postal code and city. For Spanish clients, require `postal_code` and `city` too.
- **L7** In the Combobox, arrow keys can move the active option out of view (`Combobox.svelte:76-85`; WCAG 2.4.11). Call `scrollIntoView({ block: "nearest" })` on the active `li`.
- **L8** Toasts stay on screen over the lock screen (`App.svelte:82`), and they can contain client names and file paths. Clear the toaster in `lockApp()` (`src/lib/lock.svelte.ts:42`).
- **L9** Paid and pending are shown as text only (`labels.ts:26-42`). That passes WCAG 1.4.1, but PLAN 1.14 says text + icon. Add an `aria-hidden` icon.
- **L10** `.docx` and logo bytes cross IPC as JSON number arrays (`src/lib/api/facturas.ts:66`, `files.ts:19`), about 4× the size. Send a raw body (`tauri::ipc::Request` / `InvokeBody::Raw`) when convenient.
- **L11** The wizard does not show the output-folder proposal or the Google Drive note (PLAN 1.8). It is only in Ajustes. Add a one-line summary with «Cambiar carpeta» to the wizard, or show the Drive note once on the first export. The SPEC wants Drive as the default.
- **L12** In DocumentList, a slow response can overwrite a newer one (`DocumentList.svelte:24-37`). Keep a request counter and ignore stale results.
- **L13** Licences (reminder of Phase 0 M2, task 5.8b): installers must include `crates/export/fonts/OFL.txt` and the Apache-2.0 notices of typst/krilla, because the fonts are compiled into the binary.

## Legal checks (docs/COMPLIANCE.md)

| Check | PDF (`pdf.rs` / `factura.typ`) | .docx (`docx.ts`) | Core / DB |
|---|---|---|---|
| Number + series (`2026-001`, `R-2026-001`) | ✔ | ✔ | correlative per series and year, date order, `UNIQUE`, failed issue uses no number ✔ · H1 |
| Issue date / operation date if it differs | ✔ | ✔ | future dates refused ✔ |
| Issuer name, NIF, address | ✔ | ✔ | required + NIF validated (`settings.rs:80-123`) ✔ |
| Client name, NIF, address | ✔ | ✔ | required to issue ✔ · L6 |
| Lines: description, quantity + unit, unit price, amount | ✔ | ✔ | recomputed from integer cents ✔ · L3 |
| Base, IVA rate + amount, IRPF separate, total, 2 decimals | ✔ | ✔ | `money` tests ✔ |
| ISP legend (art. 84.Uno.2.º f LIVA) | ✔ | ✔ | default wording in `model.rs:129`, editable ✔ |
| Rectificativa: own `R` series, original number + date, reason | ✔ (own box) | ✔ (shaded paragraph) | reason required, only from an issued factura ✔ · M2, M3 |
| Issued invoices never edited or deleted | — | — | triggers + `save`/`delete` refuse + read-only view, no delete button ✔ · H2 |
| Frozen copy reproducible | issuer and logo snapshotted ✔ · M4 footer | same | `content_hash` is used only for sync integrity and is not presented as a compliance feature ✔ |
| No duplicates across devices | — | — | single lease holder + `UNIQUE` ✔ (multi-device is Phase 3) · H1 |
| Verifactu | No "certificado / homologado / garantizado / Verifactu" claim in app, README or docs (scanned). The notice is in Ajustes (`Ajustes.svelte:38`) and the README. Nothing is sent to the AEAT. `IssueHook` seam ✔ | | |

## Security / GDPR

- **Locked app:** every data command goes through `open_db` (`commands.rs:78`): all of `commands.rs`, plus `files::{output_folder, choose_output_folder, reset_output_folder, open_output_folder, export_pdf, export_docx, store_logo, read_blob}` and `lock::{set_pin, remove_pin, set_auto_lock}`. Only `app_info`, `lock_status`, `unlock`, `recover_pin` and `lock_now` skip it, and none of them returns data. The app starts locked when a PIN exists, and the DOM is unmounted while locked. ✔ (M1, L8)
- **PIN:** Argon2id stored as PHC strings, 60-bit recovery code from `getrandom`, throttling after 5 tries, kept in local `device_settings` only. Paste is allowed. The PIN does not encrypt the data, and Ajustes and PRIVACIDAD say so plainly. The wait is based on the wall clock, so changing the clock skips it. That is acceptable because the data is not encrypted anyway. ✔
- **Blobs:** `read` accepts only 64 lowercase hex characters (no `..`, no `.part`), and the logo must be a PNG of at most 1 MiB. Writes go to a temporary file and are then renamed. ✔
- **`export_docx`:** ≤ 20 MiB, ZIP signature, the document id must exist, and the file name comes from the stored document. ✔ The content is trusted from our own WebView (CSP, no remote content). Acceptable.
- **File names:** reserved characters and control characters removed, trailing dots trimmed, 120 characters max. The name always starts with the document type, so it can never be a Windows device name. ✔
- **Typst:** user text reaches it only as JSON data, never as markup. The only file it can read is the logo, and it has no clock and no package imports. ✔
- **Repository:** no binary data files added. The only IBAN is the published sample `ES9121000418450200051332`; NIFs are test values (`12345678Z`, `B12345674`…); the e-mail addresses are font and licence authors. ✔
- **Network:** CSP unchanged (`connect-src` IPC only). The capabilities are still `core:*` only, and the dialog and opener plugins are used only from Rust. ✔

## WCAG 2.2 AA checklist (new screens)

| Criterion | Status |
|---|---|
| 2.1.1 / 2.1.2 Keyboard, no traps | ✔ native `<dialog>`, ARIA combobox, radios and selects. axe tests on every screen |
| 2.4.3 / 2.4.7 / 2.4.11 Focus order, visible, not obscured | ✔ `:focus-visible` 3 px, `h2` focused on each screen change and on the first field with an error · **M6**, L7 |
| 1.3.1 / 4.1.2 Labels, structure | ✔ every control has a `label`/`legend`, `aria-describedby` hint and error, tables with `caption`, `scope=col/row`, real headings |
| 4.1.3 Status messages | ✔ toasts for save, issue («Factura 2026-001: emitida.»), PDF and Word; counts in `role=status` |
| 1.4.1 Colour not alone | ✔ errors have ⚠ + text + a thicker border; states and overdue are text; checked choices have a thicker border + background · L9 |
| 1.4.3 / 1.4.11 Contrast | ✔ tokens tested in both themes (`--warn`, `--danger` included) |
| 2.5.8 Targets (44 px in Facturas) | ✔ `--target` 2.75 rem on buttons, link-buttons, choices, combobox options and controls |
| 3.3.1 / 3.3.3 Errors in plain language, next to the field, with a fix | ✔ wizard, client, catalogue, PIN and tax forms; issue problems are listed with fixes · L2 |
| 3.3.8 Accessible authentication | ✔ PIN and recovery code allow paste and `autocomplete` |
| 2.2.1 Timing | ✔ auto-lock adjustable (0 = never); drafts are saved before locking |
| 2.3.3 Reduced motion | ✔ global `prefers-reduced-motion` |
| 1.4.4 / 1.4.10 200 % text, reflow | Text size 100/125/150 % in Ajustes and rows that wrap. **Manual check of DocumentForm and DocumentView at 200 % and 360 px still pending** |
| 3.1.1 Language | ✔ app `es`, PDF `/Lang`, .docx `es-ES` |
| Tagged PDF / .docx headings + header row | ✔ (`pdf.rs` tests, `docx.test.ts`) · M5 |

## Licences

New: argon2 0.6, password-hash, blake2 (MIT/Apache-2.0); getrandom 0.3/0.4 (MIT/Apache-2.0); typst / typst-pdf / krilla / hayro 0.15
(Apache-2.0 or MIT/Apache); tauri-plugin-dialog 2.9 / opener 2.7 (Apache-2.0/MIT); `docx` 9.16 (MIT); Liberation Sans 2.x (OFL-1.1,
not Arial). All are GPL-3.0-compatible and the gate passes. L13 is a reminder about shipping the notices.

## Phase 1 "Done when" and tasks 1.1–1.22

- Issued invoice cannot be edited or deleted ✔ (tests + triggers; harden with H2). Corrective invoices reference the original ✔. Money, numbering and docx tests ✔.
- **Wizard → client → invoice → issue → PDF + .docx with correct totals, on Linux:** all the parts are tested, but no manual run on the release `.deb` is recorded. The main session must run it once, write the result in PROGRESO.md, and only then close the phase.
- All tasks 1.1–1.22 are done. Deviations: 1.8 folder proposal (L11), 1.12 due-date proposal (L1), 1.14 icon (L9), 1.15/1.16 folded (L4), 1.17 field test (M5).

## COMPLIANCE.md checkbox changes (not applied: the caller asked for no edits outside this file)

```
§1  [x] Number and series…            [x] Issue date…         [x] Issuer…            [x] Recipient… (L6)
    [x] Description…                  [x] Tax base…           [x] Reverse charge…    [x] IRPF…
    [x] Total; 2 decimals             [x] Corrective invoice… (M2, M3 pending)
    [~] Issued invoices cannot be deleted or edited — triggers + API + UI; REPLACE bypass until H2
    [~] Numbers never duplicated across devices — single lease + UNIQUE; sync in Phase 3; continuing an existing series (H1)
    [x] VAT / IRPF / reverse-charge options are settings
§2  [x] Design keeps a seam for a future, separate Verifactu module (`IssueHook`)
§3  [x] All data stays on the user's devices — SQLite in the OS app-data dir; exports go to a folder the user can see (Drive notice)
    [~] App lock with PIN — Argon2id, recovery code, auto-lock; changing it needs the current PIN (M1)
    [x] Privacy notice — PRIVACIDAD.md + Ajustes screen
§4  [~] Encryption only through published open-source libraries — Argon2 (RustCrypto) for the PIN; sync and backup in Phase 3
§5  [x] Arial not bundled; Liberation Sans embedded in PDF; .docx names Arial only
    [x] No secrets, personal data, real invoices or logos in the repository (scanned at Phase 1)
§6  notes "shell only" → "shell + Facturas + Ajustes"; 2.4.3 note M6; 3.3.1/3.3.3 → [~] (L2); 1.4.4 manual 200 % pending
```
