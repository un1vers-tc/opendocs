# Compliance checklist — opendocx

Verified by the `architect` at the end of every phase (`docs/REVIEW-phaseN.md`).
Legend: `[ ]` pending · `[x]` done and verified · `[~]` partial (note the gap).

> opendocx is a tool that generates templates. It is **not** certified or legally
> guaranteed software; the user remains responsible for what they issue.

## 1. Spanish invoicing — RD 1619/2012
- [x] Number and series on every invoice; correlative within each series, no gaps created by the app — a series started outside opendocx continues from its last number (H1, Ajustes → Numeración)
- [x] Issue date; operation date when it differs
- [x] Issuer: name / business name, NIF, address
- [x] Recipient: name / business name, NIF, address — postal code and city required for Spanish clients (REVIEW-phase1 L6 done)
- [x] Description of the operations (lines: description, quantity, unit, unit price) — PDF fields checked by `the_pdf_carries_every_mandatory_field`
- [x] Tax base, VAT rate and VAT amount per rate
- [x] Reverse charge: 0 % VAT with the wording "Inversión del sujeto pasivo" (art. 84.Uno.2.º f) Ley 37/1992)
- [x] IRPF withholding shown separately when applied (configurable: 0 / 1 / 7 / 15 %)
- [x] Total; all amounts rounded to 2 decimals
- [x] Corrective invoice: own series `R-`, references original number + date, states the reason; never dated before the original; an ordinary invoice cannot have a negative total
- [x] Issued invoices cannot be deleted or edited — only corrected (rectificativa) or archived — triggers (REPLACE too, `recursive_triggers`), API and UI; footer frozen at issue
- [x] Numbers never duplicated across devices (offline numbering design, see PLAN.md) — single lease + `UNIQUE`; transfer (commit then send), forced recovery with a new series, joining rule and max-merged counters tested over loopback; issuing blocked by unread number conflicts, «Fusionar» ones too; a restore reserves 8 tags so two recoveries never open the same series (REVIEW-phase3 H1, M3 done); `.opendocx.json` import never renumbers (issued → numberless draft). Real devices: PRUEBAS-DISPOSITIVO §4 [user]
- [x] VAT / IRPF / reverse-charge options are settings, not hardcoded
- [x] Every export carries the mandatory fields — PDF, built-in .docx and example Word template ✔; imported and step-by-step mapped Word templates: `missingFor` (`src/lib/export/templateNeeds.ts`) blocks «Guardar con mi plantilla» and the exact LibreOffice PDF while an art. 6 tag is missing, `{tipo}` required, correctives carry «Rectifica la factura … Motivo …» in `texto_legal`; «PDF con mi plantilla» is the Typst layout with every field (REVIEW-phase2 H1, M2 done)
- [x] Quarterly .xlsx for the gestor: issued facturas + rectificativas by issue date, negative rows kept, VAT-rate column, totals row

## 2. Verifactu — RD 1007/2023
- [x] No "certified", "homologado", "Verifactu" or "legally guaranteed" claim in app, README or store text (phase 0; re-scan every phase — whole repo re-scanned at the phase 5 audit: only rule docs, guard tests and the spelling dictionary)
- [x] No submission of records to AEAT, no hash chaining presented as compliance
- [x] Notice in Ajustes and README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar." — `Ajustes.svelte:41`, `README.md:12`, also PLANTILLAS.md and the release notes; `legal.test.ts` pins the wording
- [x] Design keeps a seam for a future, separate Verifactu module (`IssueHook`)

## 3. Data protection — GDPR / LOPDGDD
- [x] All data stays on the user's devices (OS user-data dir, outside the repo) — SQLite in the app-data dir; exports (PDF, .docx, .xlsx, .csv, `.opendocx.json`) go to a folder the user sees (Drive notice); editor documents and sheets in that folder, automatic copies in app-data `odoc-backups` (deleted 90 days after the newest one); exact-PDF work folder in the app cache, removed after the conversion (REVIEW-phase5 L2)
- [x] No telemetry, analytics or ads; no network except local Wi-Fi sync and opt-in AI (CSP `connect-src` = IPC only; re-checked phase 3: sockets only in Rust, TCP/UDP 47615 to private-range addresses only, listener only while unlocked and a device is linked; phase 4: editor embeds `data:` images only, links never opened in-app, exported HTML has CSP `default-src 'none'`; phase 5: AI is the only HTTPS client, in Rust (reqwest + rustls/ring), no redirects, off by default; template preview stops links; no update check. LibreOffice for the exact PDF runs locally with a fresh profile — REVIEW-phase5 L3)
- [x] Backups and sync encrypted (standard libraries, no custom crypto) — Noise XXpsk3/KKpsk2 via `snow`, HKDF-SHA256 (RustCrypto); copies are `age` passphrase files (scrypt 2^16); keys, PSKs and pairings never synced or copied; loopback tests; weak copy passwords refused (REVIEW-phase3 M5 done)
- [x] App lock with PIN or device lock — Argon2id, recovery code, auto-lock; changing or removing it needs the current PIN
- [x] Export all data (portability) — folder with `data.json` (settings, look, clients, catalogue, documents, templates), `logo-<hash8>.png` and `plantillas/*.docx` (Ajustes → Privacidad); you choose the folder, with a warning for Google Drive (REVIEW-phase2 M4, L11); one document or template also as `.opendocx.json` (5.12)
- [x] Erase a client's personal data; keep tax-required invoice data, with retention warning — anonymised row, snapshots and pre-migration copies cleaned (REVIEW-phase2 H2, M3); erasure syncs as sticky and survives «Fusionar» and «Restaurar»; one scrub list for sync and erase; copy work folders cleaned (REVIEW-phase3 M1, M2, L10 done); a `.opendocx.json` import never brings an erased client back. Old backups and exported files keep the data (PRIVACIDAD.md says so)
- [x] Untrusted imported files — editor import (.docx/.md/.txt): DOMPurify → TipTap schema → `sanitizeContent`, 50 MiB file limit, Markdown `html: false`, `zipTooBig` limits (REVIEW-phase4 M3 done); spreadsheet .xlsx: same zip limits, DTDs refused, macros never read, external/other-sheet formulas kept as values; CSV: 50 MiB, `=` kept as text; `.opendocx.json`: 5 MiB, amounts and `content_hash` re-checked, never overwrites. Word templates: macros, external links / active content refused, 100 MiB inflated / 2000 parts (REVIEW-phase2 M1, L2, `src/lib/export/template.ts`); backup copies: file size, scrypt work factor, ZIP entries, blob hashes, integrity check and exact schema
- [x] Data minimisation in exports — .docx `creator` empty; photo EXIF/XMP/IPTC/GPS stripped on insert, import and export, orientation kept (REVIEW-phase4 M7 done); sheet .xlsx carries only its title
- [~] AI: clear notice + explicit consent before any text leaves the device; API key stored locally only — off by default; consent dialog names the host, what is sent and that nothing of «Facturas» is sent, stored with date, per host (a new host asks again), revocable; revoking deletes the key from the DB, WAL and pre-migration copies; key in `secrets` (never synced, exported or backed up), never sent back to the UI or logged; each request only on «Corregir»/«Resumir», preview before any change. Gap: plain `http://` to a LAN server is not called unencrypted in the consent (REVIEW-phase5 M2); Android CA roots unverified on a phone [user]
- [x] Privacy notice: `docs/PRIVACIDAD.md` (final at the phase 5 audit) + screen in Ajustes
- [~] Android: Auto Backup and device-to-device transfer off (`allowBackup="false"`, data-extraction and full-backup rules exclude every domain); permissions INTERNET + CAMERA only (QR read in the web view with jsQR, no Google ML Kit); `scripts/check-apk.sh` checks the built APK — unverified until CI/device [CI][user]

## 4. USA
- [x] No data collection of any kind (no CCPA/CPRA obligations from tracking)
- [~] WCAG 2.2 AA (Section 508 / ADA reference level) — see section 6; every screen built; screen-reader and Android checks [user]
- [x] Encryption only through published open-source libraries — Argon2 (RustCrypto) for the PIN; `snow` (Noise) + HKDF for sync; `age` for copies

## 5. Open-source licences
- [x] Project licence GPL-3.0-or-later (`LICENSE`)
- [~] `THIRD_PARTY_LICENSES.md` generated; licence check script fails on incompatible licences — passes in CI (Linux); Windows paths fixed (REVIEW-phase0 M1, `pathToFileURL`); crates never built for opendocx targets (today `webpki-root-certs`, WebAssembly only) are listed, printed and not gated (accepted, PLAN §0.12; REVIEW-phase5 L9); full licence texts and NOTICE files of the shipped code (npm bundle, crates for Linux/Windows/Android, fonts, dictionary, Android Gradle libraries) generated into `src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt`, bundled with LICENSE and shown offline in Ajustes → Acerca de; the gate fails when the file is stale and `pnpm build` fails when bundled npm code is missing from it (M2 done in 5.8b, L13); the AppImage bundles Ubuntu libraries (GTK/WebKitGTK…, LGPL/GPL): release.yml maps every file to its package (fails on unknown files), ships the copyright files and licence texts inside and next to it, and the exact Ubuntu source packages next to it (REVIEW-phase5 H1, PLAN §0.12; first real run [CI]); HyperFormula GPL-3.0-only, docx-preview Apache-2.0, ring/rustls checked (phase 5); phase 4: spellbook (MPL-2.0), RLA-ES es_ES dictionary (GPL-3.0+ option, `dict/NOTICE.txt`), mammoth, markdown-it, dompurify checked; `PSF-2.0` allowed (argparse, CLI only); `duck@0.1.12` override pinned to its BSD-2-Clause LICENSE
- [x] Arial not bundled; Liberation Sans/Serif/Mono embedded in the PDF (invoices and editor; `editor_pdf.rs` asserts no Arial); .docx names Arial / Times New Roman / Courier New only
- [x] No secrets, personal data, real invoices or logos in the repository (`.gitignore`; scanned at Phase 1)
- [~] APK release signing: one user-owned key forever (created once with `keytool` outside the repo and backed up; `*.jks`, `*.keystore`, `keystore.properties` git-ignored); `scripts/sign-apk.sh` (zipalign + apksigner, refuses a keystore inside the repo, an unignored settings file or, with `certSha256`, any other key; passwords never printed); CI job `android.yml` signs from secrets; versionCode derived from the version (`scripts/android-version.mjs`); signing only in the `sign` job on `v*` tags in the `android-release` environment with a reviewer (REVIEW-phase3 M6 done); `release.yml` + `release-check.mjs` refuse a version not above the last tag, another identifier, per-machine NSIS or an updater. Unverified until CI runs [CI][user]; release does not gate on tests (REVIEW-phase5 M3)

## 6. Accessibility — WCAG 2.2 AA
- [x] 2.1.1 / 2.1.2 Everything operable by keyboard, no traps — shell, Facturas, Ajustes, editor (ribbon tablist + roving toolbars, Esc leaves the text, F7, Ctrl+F/H/S), spreadsheet (grid with one Tab stop, arrows, Enter/F2, Esc), template mapper (paragraph and row lists instead of mouse selection), AI and licence dialogs; REVIEW-phase4 H2 and M4 done
- [~] 2.4.3 / 2.4.7 / 2.4.11 Logical focus order, visible focus, focus not obscured — every screen; focus kept on delete confirmation; spelling panel keeps the focus (REVIEW-phase4 H2 done); the active cell scrolls clear of the sticky headers; Android system bars and keyboard insets handled (REVIEW-phase3 M7) — on a phone [user]
- [x] 1.3.1 / 4.1.2 Semantic HTML, labels on every field, ARIA only where needed — every field labelled, axe tests per screen; label in name fixed (REVIEW-phase2 M6, REVIEW-phase4 L9, L10 done); grid has row and column headers, the edited cell is labelled
- [~] 4.1.3 Status messages announced (e.g. "Factura guardada") — Toaster live region; `announce()` for saves, exports, imports, erasure, sync, pairing, copies, spelling (REVIEW-phase4 M6 done), sheet edits and AI results. Gaps: possible double reading in the spreadsheet (REVIEW-phase5 L8); Orca / NVDA / TalkBack run pending [user] (PRUEBAS-DISPOSITIVO §9)
- [~] 1.4.3 / 1.4.11 Contrast ≥ 4.5:1 text, ≥ 3:1 UI, light and dark themes — tokens tested (`contrast.test.ts`); exported HTML has fixed light/dark colours (REVIEW-phase4 L3 done). Gap: cells inside a spreadsheet selection differ by a light background only (REVIEW-phase5 L7)
- [x] 1.4.1 Colour never the only cue (paid / pending has text + icon) — Facturas states in words plus icon (✔ paid, ⏳ pending, ⚠ overdue); editor: pressed = border + bold, spelling = wavy underline, find = outline; spreadsheet: active cell = thick frame, selected row/column headers inverted + underlined, formula errors = ⚠ + code + explanation in words
- [~] 1.4.4 / 1.4.10 Text to 200 % and reflow without loss; follows Android font size — text size 100/125/150 % in Ajustes; phone layout: tables become cards, checked at 320 px with text at 200 % (REVIEW-phase3 L16 done); editor zoom 100–200 % starting from the text size (REVIEW-phase4 M5 done); the spreadsheet scrolls in two directions (data table exception). Android font size [user]
- [x] 2.5.8 Targets ≥ 24×24 px (44×44 px in "Facturas") — shell + Facturas + Ajustes (44 px), editor (≥ 32 px), spreadsheet cells and tools (36 px), licence list (44 px)
- [x] 3.3.1 / 3.3.3 Plain-language errors next to the field, with a fix suggestion — forms; issue problems link to their fields (REVIEW-phase1 L2 done); a failed save says why and never drops the text (REVIEW-phase4 H1 done, same in the spreadsheet); phones get a way forward (H3 done); AI errors, «Celda» box and formula errors in words
- [x] 2.3.1 / 2.3.3 No flashing; respects reduced motion — the app has no animations or transitions and a global `prefers-reduced-motion` reset (`theme.css:292`); animated GIFs are inserted as a still image (REVIEW-phase4 L14 done)
- [x] 3.1.1 `lang="es"` in app, exported HTML, PDF and .docx — app, editor text (`es-ES`), PDF (`/Lang es-ES`), .docx (`w:lang es-ES`), editor HTML export (`lang="es"`); licence texts marked `lang="en"` (3.1.2)
- [x] Exported PDF: title, language, reading order (tagged where the library allows) — Typst tagged PDF, `crates/export/tests/pdf.rs`; editor PDF too (`crates/export/tests/editor_pdf.rs`: StructTreeRoot, Lang, Title, Alt); images without alt text are artifacts (REVIEW-phase4 L4 done); exact LibreOffice PDF refused unless tagged with language and title (`office.rs::check_pdf`; REVIEW-phase5 L4)
- [x] Exported .docx: real headings and table header rows — `src/lib/export/docx.test.ts`; example Word template too; editor .docx (`src/features/editor/io/io.test.ts`: Heading 1–3, `tblHeader`, alt text, `es-ES`, PAGE/NUMPAGES); imported templates depend on the user's file (PLANTILLAS.md explains the header row); sheet .xlsx: bold title row, frozen and repeated on every printed page
- [~] `docs/ACCESIBILIDAD.md` statement; manual test notes for Orca, NVDA, TalkBack — statement final (phase 5 audit), with the editor and spreadsheet keyboard models and known limits; manual steps in PRUEBAS-DISPOSITIVO §9 — results pending [user]

## 7. Questions for the gestor
The safest design is in place for each point below, but the user's gestor decides. The same
questions are in README.md («Preguntas para tu gestor»), in plain Spanish.
1. Whether storing invoice records in opendocx makes it a "sistema informático de facturación" under RD 1007/2023 once that obligation starts for the self-employed, and what to use then.
2. The recovery series opened when a lost device held the numbering (`B-2026-001`, `RB-2026-001`) and the per-device numbering of quotes and delivery notes.
3. The IRPF rate, and when reverse charge (inversión del sujeto pasivo) or 10 % VAT applies; the exact wording of both legends (editable in Ajustes).
4. Rectification "por diferencias" (a corrective invoice with negative amounts that references the original and the reason).
5. How long to keep invoices and what to do after that period (there is no in-app purge).
6. Whether full invoices with the client's name, NIF and address are always needed (opendocx requires them to issue), or simplified invoices would sometimes be allowed.
