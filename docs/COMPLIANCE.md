# Compliance checklist — opendocx

Verified by the `architect` at the end of every phase (`docs/REVIEW-phaseN.md`).
Legend: `[ ]` pending · `[x]` done and verified · `[~]` partial (note the gap).

> opendocx is a tool that generates templates. It is **not** certified or legally
> guaranteed software; the user remains responsible for what they issue.

## 1. Spanish invoicing — RD 1619/2012
- [x] Number and series on every invoice; correlative within each series, no gaps created by the app — a series started outside opendocx continues from its last number (H1, Ajustes → Numeración)
- [x] Issue date; operation date when it differs
- [x] Issuer: name / business name, NIF, address
- [x] Recipient: name / business name, NIF, address — postal code and city not yet required for the client (REVIEW-phase1 L6)
- [x] Description of the operations (lines: description, quantity, unit, unit price) — PDF fields checked by `the_pdf_carries_every_mandatory_field`
- [x] Tax base, VAT rate and VAT amount per rate
- [x] Reverse charge: 0 % VAT with the wording "Inversión del sujeto pasivo" (art. 84.Uno.2.º f) Ley 37/1992)
- [x] IRPF withholding shown separately when applied (configurable: 0 / 1 / 7 / 15 %)
- [x] Total; all amounts rounded to 2 decimals
- [x] Corrective invoice: own series `R-`, references original number + date, states the reason; never dated before the original; an ordinary invoice cannot have a negative total
- [x] Issued invoices cannot be deleted or edited — only corrected (rectificativa) or archived — triggers (REPLACE too, `recursive_triggers`), API and UI; footer frozen at issue
- [~] Numbers never duplicated across devices (offline numbering design, see PLAN.md) — single lease + `UNIQUE`; transfer (commit then send), forced recovery with a new series, joining rule and max-merged counters tested over loopback; issuing blocked by unread number conflicts. Gaps: a restored device takes its tag from the copy's old device list, so two recoveries can open the same series (REVIEW-phase3 H1); «Fusionar» conflicts do not block issuing (M3)
- [x] VAT / IRPF / reverse-charge options are settings, not hardcoded
- [~] Every export carries the mandatory fields — PDF, built-in .docx and example Word template ✔; imported Word templates: missing tags reported only at import, not enforced when saving, `{tipo}` not required (REVIEW-phase2 H1, M2)
- [x] Quarterly .xlsx for the gestor: issued facturas + rectificativas by issue date, negative rows kept, totals row (REVIEW-phase2 L5 for the VAT-rate column)

## 2. Verifactu — RD 1007/2023
- [x] No "certified", "homologado", "Verifactu" or "legally guaranteed" claim in app, README or store text (phase 0; re-scan every phase — re-scanned phase 4)
- [x] No submission of records to AEAT, no hash chaining presented as compliance
- [x] Notice in Ajustes and README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar."
- [x] Design keeps a seam for a future, separate Verifactu module (`IssueHook`)

## 3. Data protection — GDPR / LOPDGDD
- [x] All data stays on the user's devices (OS user-data dir, outside the repo) — SQLite in the app-data dir; exports go to a folder the user sees (Drive notice); editor documents in that folder, automatic copies in app-data `odoc-backups` (never pruned, REVIEW-phase4 L6)
- [x] No telemetry, analytics or ads; no network except local Wi-Fi sync and opt-in AI (CSP `connect-src` = IPC only; re-checked phase 3: sockets only in Rust, TCP/UDP 47615 to private-range addresses only, listener only while unlocked and a device is linked; AI not built; phase 4: editor embeds `data:` images only, links never opened in-app, exported HTML has CSP `default-src 'none'`)
- [x] Backups and sync encrypted (standard libraries, no custom crypto) — Noise XXpsk3/KKpsk2 via `snow`, HKDF-SHA256 (RustCrypto); copies are `age` passphrase files (scrypt 2^16); keys, PSKs and pairings never synced or copied; loopback tests. Gap: weak copy passwords accepted (REVIEW-phase3 M5)
- [x] App lock with PIN or device lock — Argon2id, recovery code, auto-lock; changing or removing it needs the current PIN
- [x] Export all data (portability) — folder with `data.json` (settings, look, clients, catalogue, documents, templates), `logo-<hash8>.png` and `plantillas/*.docx` (Ajustes → Privacidad); you choose the folder, with a warning for Google Drive (REVIEW-phase2 M4, L11)
- [~] Erase a client's personal data; keep tax-required invoice data, with retention warning — anonymised row, snapshots and pre-migration copies cleaned (REVIEW-phase2 H2, M3 fixed per PROGRESO); erasure syncs as sticky and survives «Fusionar». Gaps: «Restaurar» an older copy brings the client back (REVIEW-phase3 M1); sync scrubs pending rectificativas (M2); crash leftovers of copy work folders (L10)
- [~] Untrusted imported files — editor import (.docx/.md/.txt): DOMPurify → TipTap schema → `sanitizeContent`, 50 MiB file limit, Markdown `html: false`; gap: no unzipped-size / part-count limit for .docx (REVIEW-phase4 M3). Word templates: macros, external links / active content refused, 100 MiB inflated / 2000 parts (REVIEW-phase2 M1, L2, `src/lib/export/template.ts`); backup copies: file size, scrypt work factor, ZIP entries, blob hashes, integrity check and exact schema
- [~] Data minimisation in exports — .docx `creator` empty; editor photos keep EXIF/GPS metadata in .odoc, .docx, PDF and HTML (REVIEW-phase4 M7)
- [ ] AI: clear notice + explicit consent before any text leaves the device; API key stored locally only
- [x] Privacy notice: `docs/PRIVACIDAD.md` + screen in Ajustes
- [~] Android: Auto Backup and device-to-device transfer off (`allowBackup="false"`, data-extraction and full-backup rules exclude every domain); permissions INTERNET + CAMERA only (QR read in the web view with jsQR, no Google ML Kit); `scripts/check-apk.sh` checks the built APK — unverified until CI/device [CI][user]

## 4. USA
- [x] No data collection of any kind (no CCPA/CPRA obligations from tracking)
- [~] WCAG 2.2 AA (Section 508 / ADA reference level) — see section 6; shell + Facturas + Ajustes + editor
- [x] Encryption only through published open-source libraries — Argon2 (RustCrypto) for the PIN; `snow` (Noise) + HKDF for sync; `age` for copies

## 5. Open-source licences
- [x] Project licence GPL-3.0-or-later (`LICENSE`)
- [~] `THIRD_PARTY_LICENSES.md` generated; licence check script fails on incompatible licences — passes in CI (Linux); fails open on Windows paths (M1); full licence texts and NOTICE files of the shipped code (npm bundle, crates for Linux/Windows/Android, fonts, dictionary, Android Gradle libraries) generated into `src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt`, bundled with LICENSE and shown offline in Ajustes → Acerca de; the gate fails when the file is stale and `pnpm build` fails when bundled npm code is missing from it (M2 done in 5.8b, L13); open: the AppImage also bundles system libraries (GTK/WebKitGTK, LGPL) whose texts are not in the file; phase 4: spellbook (MPL-2.0), RLA-ES es_ES dictionary (GPL-3.0+ option, `dict/NOTICE.txt`), mammoth, markdown-it, dompurify checked; `PSF-2.0` allowed (argparse, CLI only); `duck@0.1.12` override pinned to its BSD-2-Clause LICENSE
- [x] Arial not bundled; Liberation Sans/Serif/Mono embedded in the PDF (invoices and editor; `editor_pdf.rs` asserts no Arial); .docx names Arial / Times New Roman / Courier New only
- [x] No secrets, personal data, real invoices or logos in the repository (`.gitignore`; scanned at Phase 1)
- [~] APK release signing: one user-owned key forever (created once with `keytool` outside the repo and backed up; `*.jks`, `*.keystore`, `keystore.properties` git-ignored); `scripts/sign-apk.sh` (zipalign + apksigner, refuses a keystore inside the repo, an unignored settings file or, with `certSha256`, any other key; passwords never printed); CI job `android.yml` signs from secrets; versionCode derived from the version (`scripts/android-version.mjs`) — unverified until CI runs [CI][user]. Gap: CI signs on PRs in the same job as build-time code (REVIEW-phase3 M6)

## 6. Accessibility — WCAG 2.2 AA
- [~] 2.1.1 / 2.1.2 Everything operable by keyboard, no traps — shell + Facturas + Ajustes + editor (ribbon tablist + roving toolbars, Esc leaves the text); gaps: spelling panel loses the focus after «Cambiar por» (REVIEW-phase4 H2); «Márgenes» list opens a dialog while arrowing (M4, 3.2.2)
- [~] 2.4.3 / 2.4.7 / 2.4.11 Logical focus order, visible focus, focus not obscured — Facturas + Ajustes + sync/backup screens; focus kept on delete confirmation (REVIEW-phase1 M6); Android system bars / keyboard insets missing (REVIEW-phase3 M7) [user]; editor: focus lost in the spelling panel (REVIEW-phase4 H2)
- [~] 1.3.1 / 4.1.2 Semantic HTML, labels on every field, ARIA only where needed — shell + Facturas + Ajustes; every field labelled, axe tests per screen; label in name (2.5.3) fails in «Plantillas de Word» (REVIEW-phase2 M6) and «Quitar de la lista» (REVIEW-phase4 L9); editor fields labelled, placeholder-only visible labels (L10)
- [~] 4.1.3 Status messages announced (e.g. "Factura guardada") — Toaster live region; `announce()` for saves, exports, template import, erasure, sync results, pairing, copies; double reading in the pairing dialog (REVIEW-phase3 L9); editor: «Guardado», find count, spelling actions — misspelled word not reliably announced (REVIEW-phase4 M6), «Guardado» after every pause (L2); screen-reader check pending
- [~] 1.4.3 / 1.4.11 Contrast ≥ 4.5:1 text, ≥ 3:1 UI, light and dark themes — tokens tested; shell + Facturas + Ajustes + editor; exported HTML uses `GrayText` (REVIEW-phase4 L3)
- [~] 1.4.1 Colour never the only cue (paid / pending has text + icon) — Facturas states in words plus icon (✔ paid, ⏳ pending, ⚠ overdue); editor: pressed = border + bold, spelling = wavy underline, find = outline; spreadsheet: active cell = thick frame, selected row/column headers inverted + underlined, formula errors = ⚠ + code + explanation in words
- [~] 1.4.4 / 1.4.10 Text to 200 % and reflow without loss; follows Android font size — text size 100/125/150 % in Ajustes; phone layout: tables become cards, one-column actions, checked at 360 px (320 px pending, REVIEW-phase3 L16); Android font size [user]; editor document text in pt ignores the text size and there is no zoom (REVIEW-phase4 M5)
- [~] 2.5.8 Targets ≥ 24×24 px (44×44 px in "Facturas") — shell + Facturas + Ajustes + editor (≥ 32 px); spreadsheet cells and tools ≥ 36 px
- [~] 3.3.1 / 3.3.3 Plain-language errors next to the field, with a fix suggestion — forms done; issue problems not yet linked to their fields (REVIEW-phase1 L2); editor dialogs done; a failed save shows a generic message and leaving loses the text (REVIEW-phase4 H1); phone «no se puede» gives no way forward (H3)
- [~] 2.3.1 / 2.3.3 No flashing; respects reduced motion — shell + Facturas + Ajustes + editor; animated GIFs in documents play (REVIEW-phase4 L14)
- [x] 3.1.1 `lang="es"` in app, exported HTML, PDF and .docx — app, editor text (`es-ES`), PDF (`/Lang es-ES`), .docx (`w:lang es-ES`), editor HTML export (`lang="es"`)
- [x] Exported PDF: title, language, reading order (tagged where the library allows) — Typst tagged PDF, `crates/export/tests/pdf.rs`; editor PDF too (`crates/export/tests/editor_pdf.rs`: StructTreeRoot, Lang, Title, Alt); decorative images not marked as artifacts (REVIEW-phase4 L4)
- [x] Exported .docx: real headings and table header rows — `src/lib/export/docx.test.ts`; example Word template too; editor .docx (`src/features/editor/io/io.test.ts`: Heading 1–3, `tblHeader`, alt text, `es-ES`, PAGE/NUMPAGES); imported templates depend on the user's file (PLANTILLAS.md explains the header row)
- [~] `docs/ACCESIBILIDAD.md` statement; manual test notes for Orca, NVDA, TalkBack — statement exists (tense fix M4); editor keyboard model (Esc, F7, Ctrl+F/H/S) not yet described (REVIEW-phase4 L15); screen-reader notes pending

## 7. Questions for the gestor
The safest design is in place for each point below, but the user's gestor decides. The same
questions are in README.md («Preguntas para tu gestor»), in plain Spanish.
1. Whether storing invoice records in opendocx makes it a "sistema informático de facturación" under RD 1007/2023 once that obligation starts for the self-employed, and what to use then.
2. The recovery series opened when a lost device held the numbering (`B-2026-001`, `RB-2026-001`) and the per-device numbering of quotes and delivery notes.
3. The IRPF rate, and when reverse charge (inversión del sujeto pasivo) or 10 % VAT applies; the exact wording of both legends (editable in Ajustes).
4. Rectification "por diferencias" (a corrective invoice with negative amounts that references the original and the reason).
5. How long to keep invoices and what to do after that period (there is no in-app purge).
6. Whether full invoices with the client's name, NIF and address are always needed (opendocx requires them to issue), or simplified invoices would sometimes be allowed.
