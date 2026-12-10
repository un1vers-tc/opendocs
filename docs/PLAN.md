# opendocx — PLAN

Architecture plan for docs/SPEC.md. UI strings are Spanish (Spain); code, comments and commits are English. Licence: **GPL-3.0-or-later**.
opendocx makes templates and documents that the user reviews and issues. It is not certified invoicing software (no Verifactu, nothing is sent to AEAT).

## 1. Stack decisions

| Area | Choice | Why (one line) |
|---|---|---|
| Shell | Tauri v2 (Rust stable 1.97, MSRV 1.80) | One codebase builds Android APK, Windows NSIS .exe and Linux .deb/AppImage with a small binary. |
| Frontend | Svelte 5 (runes) + Vite 6 + TypeScript strict | Small runtime, little boilerplate, easy to read for a student, works well in Android WebView. |
| Logic location | Business rules in Rust (`crates/core`); TS only for UI and live preview | One place for numbering, immutability and money rules; `cargo test` covers them without a UI. |
| Storage | **SQLite via `rusqlite` (bundled)**, opened only from Rust commands. Not tauri-plugin-sql, not JSON files | Transactions make numbering atomic, triggers enforce immutability, and a `local_seq` column gives cheap change detection for sync. Works on Android. JSON files cannot do atomic counters or partial merges. |
| DB location | OS app-data dir (`app_data_dir()`), `opendocx.sqlite3`, WAL mode | Outside the repo. On Android it is in the app sandbox. |
| At-rest protection | App lock (PIN as Argon2id hash, or biometric on Android); backups and sync always encrypted; DB file relies on OS/app sandbox | SQLCipher would add OpenSSL/NDK build pain. Can be added later behind a feature flag. |
| Money | `i64` integer **cents**; quantities `i64` **milli-units** (3 dp); rates in **basis points** (2100 = 21 %) | No floats anywhere in stored or computed amounts. |
| Rounding | Half away from zero (commercial rounding), symmetric for negatives | Matches usual Spanish practice and Excel `REDONDEAR`. Rectificativas round the same way. |
| Formulas | line = round(qty_milli × price_cents / 1000); base = Σ line; IVA = round(base × iva_bp / 10000); IRPF = round(base × irpf_bp / 10000); total = base + IVA − IRPF | Tax is computed once on the base (one rate per invoice), so there is no per-line drift. All values are shown to 2 dp. |
| TS mirror | `src/lib/money.ts` uses the same algorithm with `Number` (guard ≤ 2^53) | Shared JSON test vectors `tests/fixtures/money.json` run in both Vitest and cargo test. |
| PDF | **Typst** compiler embedded in Rust (`typst` + `typst-pdf` 0.14) | Pure Rust, so it runs the same on Android and desktop (Android WebView has no `print()`). Output is tagged PDF by default, with PDF/UA-1 when the template validates. |
| Sync transport | Raw TCP + **Noise protocol** (`snow`), PC is the server | Standard published protocol and library. Gives mutual authentication with the pairing PSK and needs no TLS certificates. |
| Discovery | Last known IP:port, then mDNS (`mdns-sd`), then manual IP entry | Works on home Wi-Fi without any cloud service. |

## 2. Libraries (all GPL-3.0-compatible; checked in CI with cargo-deny and an npm licence checker)

| Purpose | Package | Licence |
|---|---|---|
| App shell / plugins | tauri 2, @tauri-apps/api, tauri-plugin-dialog, -fs, -opener, -os | MIT/Apache-2.0 |
| QR scan (Android) | tauri-plugin-barcode-scanner (official) | MIT/Apache-2.0 |
| Biometric lock (Android) | tauri-plugin-biometric (official) | MIT/Apache-2.0 |
| Share sheet (Android) | In-repo Kotlin plugin `plugins/share` (ACTION_SEND + FileProvider) | GPL-3.0 (ours) |
| UI framework | svelte 5, vite, typescript, svelte-check | MIT / MIT / Apache-2.0 |
| Icons | lucide-svelte | ISC |
| SQLite | rusqlite (`bundled`), rusqlite_migration | MIT / Apache-2.0 |
| IDs / time | uuid (v7), time | MIT/Apache-2.0 |
| docx/dotx export | `docx` (npm). dotx = same package + content-type rewrite with JSZip | MIT; JSZip MIT/GPL-3 dual |
| Fill imported template | docxtemplater (open-source core) + pizzip | MIT; pizzip MIT/GPL-3 dual |
| docx preview / mapping UI | docx-preview | Apache-2.0 |
| docx → editor (Tab 2) | mammoth | BSD-2-Clause |
| Markdown open | markdown-it | MIT |
| HTML sanitise | DOMPurify | MPL-2.0 OR Apache-2.0 |
| PDF | typst, typst-pdf, typst-assets (via `typst-as-lib` wrapper) | Apache-2.0 (wrapper MIT) |
| Optional docx→PDF (desktop) | System LibreOffice `soffice --headless` if installed (not bundled) | MPL-2.0 (external process) |
| xlsx export | rust_xlsxwriter | MIT/Apache-2.0 |
| xlsx/CSV import | calamine, csv | MIT / MIT/Unlicense |
| Spreadsheet formulas | HyperFormula with `esES` language pack (SUMA, PROMEDIO) | GPL-3.0 (dual licence; we use GPL) |
| QR generation | qrcode (Rust) → SVG | MIT/Apache-2.0 |
| Sync handshake/channel | snow (Noise XXpsk3 / KKpsk2, X25519, ChaChaPoly, BLAKE2s) | Apache-2.0/MIT |
| KDF / AEAD / hash | argon2, hkdf, sha2, chacha20poly1305 (RustCrypto), rand/getrandom, zeroize | MIT/Apache-2.0 |
| Async / net | tokio, mdns-sd, serde, serde_json | MIT / Apache-2.0/MIT |
| Backup container | zip | MIT |
| Rich-text editor | TipTap 3 core + MIT extensions only (no Pro/Cloud), ProseMirror | MIT |
| Spanish spell-check | spellbook (Hunspell-compatible, Rust) + LibreOffice es_ES dictionary (rla-es) | MPL-2.0 + GPL-3/LGPL-3/MPL-1.1 tri |
| AI (phase 5, optional) | reqwest (rustls), keyring (desktop secret storage) | MIT/Apache-2.0 |
| Fonts bundled | Liberation Sans 2.x (Arial metric-compatible); Arial used only if installed on the system | SIL OFL-1.1 (aggregated font, not linked code) |
| Tests | vitest, @testing-library/svelte, jsdom, axe-core; cargo test, proptest | MIT / MIT / MIT / MPL-2.0; MIT/Apache-2.0 |
| Licence tooling | cargo-deny, cargo-about, license-checker-rseidelsohn | MIT/Apache-2.0, BSD-3 |

Rejected: SheetJS (only the CDN build is current), pdfmake/jsPDF (no tagged PDF), TipTap Pro "Pages" (proprietary), SQLCipher (build complexity).

## 3. Repository layout

```
/                      CLAUDE.md README.md LICENSE THIRD_PARTY_LICENSES.md .gitignore deny.toml about.toml
docs/                  SPEC PLAN PROGRESO COMPLIANCE PRIVACIDAD ACCESIBILIDAD REVIEW-phaseN FABLE-N
package.json pnpm-lock.yaml vite.config.ts tsconfig.json svelte.config.js vitest.config.ts
src/                   Svelte app
  app/                 App.svelte, Shell (tabs "Facturas y albaranes" | "Word y Excel" | "Ajustes"), lock screen
  lib/ui/              Button, Field (label+error), Select, Dialog, Toast (aria-live), Table, theme.css (purple, light/dark)
  lib/api/             typed invoke() wrappers, one file per command group
  lib/i18n/es.ts       all UI strings
  lib/money.ts format.ts (Intl es-ES)
  features/facturas/   wizard/ clients/ catalogue/ documents/ payments/ reports/ templates/ export/
  features/editor/     tiptap setup, ribbon (Inicio, Insertar, Diseño, Exportar), spell plugin, export (docx/html/pdf)
  features/hoja/       grid, hyperformula adapter, xlsx/csv io
  features/sync/       pairing (QR show/scan), devices list, backup import/export
  features/ajustes/    issuer data, taxes, privacy, accessibility, Verifactu notice, AI consent
src-tauri/             Tauri app crate (thin): main.rs, lib.rs, commands/*.rs, tauri.conf.json, capabilities/, icons/, gen/android/
  resources/fonts/     LiberationSans-*.ttf
  resources/dict/      es_ES.aff es_ES.dic
  resources/typst/     factura.typ, editor.typ
crates/core/           model, money, numbering, db (migrations, triggers), immutability, gdpr, hlc — no Tauri dependency
crates/sync/           pairing, noise channel, protocol, merge, backup format
crates/export/         typst pdf, xlsx report, docx helpers for snapshots
plugins/share/         Android Kotlin share plugin
tests/fixtures/        money.json, numbering cases, sample invented docx template
.github/workflows/     ci.yml (lint, test, licences), release.yml (deb/AppImage on ubuntu-22.04, nsis on windows-latest, apk)
```
Cargo workspace: `crates/*` + `src-tauri`. Never committed: `/data`, `*.opendocx-backup`, `.env`, `*.keystore`, `*.jks`, `*.sqlite3*`, `exports/`.

## 4. Data model (SQLite, migrations in crates/core)

Every **synced** table has these columns: `id TEXT PK` (UUIDv7), `hlc TEXT` (hybrid logical clock `ms13-ctr4-dev8`, sorts as a string), `origin_device TEXT`, `local_seq INTEGER` (increases on every local write or applied remote change), `deleted INTEGER` (tombstone), `created_at`.

| Table | Fields (beyond the sync columns) | Synced |
|---|---|---|
| settings | key, value_json. Issuer: legal_name, trade_name, nif, address, postal_code, city, province, phone, email, iban, logo_blob, default_iva_bp, default_irpf_bp, isp_legend, reduced_vat_legend, payment_terms_days | yes (LWW per key) |
| device_settings | key, value_json: theme, font_scale, pin_hash, output_dir, author_name (Tab 2), ai_enabled, ai_consent_at | no |
| clients | name, nif, address, postal_code, city, province, country, email, phone, notes, erased_at | yes |
| catalogue_items | description, unit (`m2`/`ml`/`h`/`ud`), unit_price_cents, active | yes |
| series | code (`F`, `R`, `P`, `A`, optional custom), kind, format (`{Y}-{N:03}`, `R-{Y}-{N:03}`, `P-…`, `A-…`), active | yes |
| series_counters | id=`code:year`, series_code, year, last_number, last_issue_date, lease_holder_device, lease_epoch | yes (custom merge) |
| documents | kind (`factura`/`rectificativa`/`presupuesto`/`albaran`), status (`borrador`/`emitida`), series_code, year, number, display_number, issue_date, operation_date?, due_date?, client_id, client_snapshot_json, issuer_snapshot_json, iva_mode (`general`/`reducido`/`isp`/`otro`), iva_bp, irpf_bp, base_cents, iva_cents, irpf_cents, total_cents, legal_text, notes, payment_status (`pendiente`/`pagada`), paid_at?, rectifies_id?, rectification_reason?, rectification_type (`diferencias`/`sustitucion`)?, rectified_by_id?, source_id? (quote→invoice / duplicate), template_id, archived, issued_at, issued_by_device, content_hash (SHA-256 of canonical issued data) | yes |
| document_lines | document_id, position, catalogue_item_id?, description, quantity_milli, unit, unit_price_cents, amount_cents | yes |
| templates | name, kind (`builtin`/`docx_import`/`json`), source_blob (original .docx), mapped_blob (tagged .docx), field_map_json, style_json (colours, logo position, fonts for the Typst layout), is_default | yes |
| blobs | hash (SHA-256 PK), mime, size; bytes stored in `app_data/blobs/<hash>` | yes (content-addressed) |
| devices | device_id, name, platform, static_pubkey, paired_at, last_ip, last_port, last_seen_at, revoked_at, is_self | no (local trust store) |
| sync_state | peer_device_id, last_seq_received, last_sync_at, last_error | no |
| audit_log | at, device, action (`issue`/`rectify`/`archive`/`erase_client`/`lease_transfer`/`lease_recover`/`restore`), entity_id, details_json; append-only | yes |
| recent_docs (Tab 2) | path, title, kind, opened_at | no |

Document and template JSON format (`.opendocx.json`): `{format:"opendocx-template", version:1, name, layout, fields, styles}`. The logo is only included if the user chooses to.

## 5. Offline numbering (no duplicates, correlative per series)

| Option | Duplicates | Correlative | Keeps `2026-001` | Offline issuing on both devices |
|---|---|---|---|---|
| A. Series per device (`2026-001` PC, `M-2026-001` phone) | none | yes, per series | PC only | yes |
| B. Range reservation (PC 1–499, phone 500–999) | none | **no**: numbers and dates interleave, leaving gaps and out-of-order dates | broken | yes |
| C. Number given only at issue by one authority (PC) | none | yes | yes | phone cannot issue |
| **D (chosen). C plus a transferable per-series lease** | none | yes | yes | the device that holds the lease can |

**Design D.** For each `(series, year)` there is a counter row with `lease_holder_device` and `lease_epoch`.
- Only the lease holder can run `issue()`. Drafts can be created and edited on any device, offline, without a number.
- `issue()` is one SQLite transaction. It checks that the device holds the lease, that issue_date ≥ last_issue_date, and that the issue_date year equals the series year. Then it sets `n = last_number + 1`, formats `display_number`, freezes the snapshots and `content_hash`, sets status to `emitida`, and writes the audit_log entry. A `UNIQUE(series_code, year, number)` index acts as a last guard.
- Default: the device that completes the first-run wizard holds every lease. Ajustes shows "Esta serie se emite en: PC de casa".
- **Transfer** ("Emitir desde este dispositivo") happens only over a live authenticated sync session. The holder commits first (holder = requester, epoch + 1) and then sends the counter row. If the link drops, the requester gets that row at the next sync. At no point do two devices hold the lease; at worst, nobody holds it until the next sync.
- Counter merge: the row with the higher `lease_epoch` wins; `last_number = max`; `last_issue_date = max`.
- **Recover a lost device's lease** ("Recuperar serie", for example a lost phone): force epoch + 1, after a warning and a typed confirmation, logged in audit_log. If the old device comes back and has issued offline, the clash is detected at sync (same series, year and number, different id). Both documents are flagged `conflicto_numeracion`, issuing is blocked, and the user is guided to resolve it. Nothing is merged silently.
- Restoring a backup never grants a lease by itself. It needs "Recuperar serie" as above.
- Optional fallback, off by default: a separate device series (`M-{Y}-{N:03}`), allowed by art. 6.1.a RD 1619/2012 when there are reasons for separate series. It is labelled "Consulta con tu gestor".
- Formats: invoice `{Y}-{N:03}`, corrective `R-{Y}-{N:03}` (a separate series is required by art. 6.1.a), quote `P-{Y}-{N:03}`, delivery note `A-{Y}-{N:03}`. Numbers wider than 999 just grow (`2026-1000`). The counter restarts each year.

## 6. Sync design

**Roles.** The desktop is the server: a TCP listener on port 47615 (configurable; falls back to a random port), active while the app is open. The phone is always the client. Only "Facturas" data is synced. Tab 2 files are not.

**Pairing (QR).**
1. On the PC, "Vincular móvil" creates a pairing token `T` (32 random bytes, single use, expires in 5 min) and shows a QR with `opendocx://pair?v=1&h=<ip>&p=<port>&t=<b64url T>&fp=<first 16 bytes of SHA-256(PC static pubkey)>&n=<PC name>`. If the PC has several IPv4 addresses, they are listed comma-separated.
2. The phone scans it (barcode-scanner plugin) and connects. Handshake: Noise `XXpsk3_25519_ChaChaPoly_BLAKE2s` with `psk = HKDF-SHA256(ikm=T, salt="opendocx", info="pair-v1")`. The phone checks `fp` against the PC's static key.
3. Inside the channel, both sides exchange device_id, name and platform, and derive the long-term secret `S = HKDF-SHA256(ikm=T ‖ handshake_hash, info="sync-v1")`. Each side stores S and the peer's static public key in `devices`. T is destroyed. The PC asks "¿Vincular 'Móvil de …'?" to confirm.
- Device static X25519 keys are created on first run. On desktop they are stored in the OS keyring when one is available, otherwise in an app-data file with 0600 permissions. On Android they are stored in app-private storage.

**Sessions.** Noise `KKpsk2` (both static keys known) with `psk = S`. An unpaired or revoked key fails the handshake. Sync runs automatically when the app opens (and when it returns from background on the phone), and when the user taps "Sincronizar". Frames carry ≤ 64 KiB of JSON and are chunked. Noise provides per-message nonces, which prevents replay inside a session.

**Protocol.** `HELLO{device_id, schema_version, app_version}`. If the schema versions differ, sync stops with "Actualiza opendocx en ambos dispositivos". Then `CHANGES{rows where local_seq > peer watermark}` in batches each way, then `ACK{new watermark}`. Lease and counter operations (`LEASE_REQUEST`/`LEASE_GRANT`) run only inside a session. Missing blobs are fetched with `BLOB_GET{hash}`. The HLC is updated as max(local, received) on every apply.

**Conflict rules.**
| Entity | Rule |
|---|---|
| settings, device trust | LWW per key by HLC (ties broken by device_id) |
| clients, catalogue, templates, series | LWW per row by HLC; a tombstone wins over an older edit; `erased_at` is sticky (never un-erased) |
| draft documents and their lines | Whole-document LWW. The losing version is kept as a new draft "(copia en conflicto)" |
| issued documents | Fiscal fields are immutable (identical everywhere because only the lease holder issues). Only payment_status/paid_at (LWW), archived (sticky true) and rectified_by_id (set once) can change. A different content_hash for the same id means corruption: alert, keep both |
| series_counters | Higher lease_epoch wins; last_number and last_issue_date = max |
| audit_log, blobs | Union (append-only, content-addressed) |

**Revocation.** In "Dispositivos vinculados" → "Desvincular", set `revoked_at` and delete S. Later handshakes then fail. If the revoked device held a lease, offer "Recuperar serie". Re-pairing needs a new QR.

**Backup file `.opendocx-backup`** ("Exportar copia" / "Importar copia"):
- Header (used as AEAD AAD): magic `ODXB`, format version u16 = 1, KDF id = Argon2id, m = 64 MiB, t = 3, p = 1, salt 16 B, AEAD id = XChaCha20-Poly1305, nonce 24 B, created_at, app_version.
- Key = Argon2id(password, salt) → 32 B. Body = AEAD(ZIP{`manifest.json`, `data.json` (full portable export, also used for GDPR portability), `blobs/<hash>`}). Limit 200 MiB. Keys are zeroized after use.
- Password: at least 10 characters, with a strength hint. It is never stored. A wrong password gives "Contraseña incorrecta o archivo dañado".
- Import modes: "Fusionar" (same merge rules as sync) or "Restaurar en este dispositivo" (replace, after confirmation). Neither mode grants leases (see §5).

## 7. Immutability and data lifecycle

- **Issued invoices (`emitida`)** cannot be deleted or edited. SQLite `BEFORE UPDATE/DELETE` triggers abort on any fiscal column of `documents` and on any `document_lines` row of an issued document. The Rust API exposes no edit path. Only payment_status, paid_at, archived and rectified_by_id can change.
- Drafts can be edited and deleted (deletion is a tombstone). Quotes and delivery notes can be edited until they are issued, and their numbers are never reused.
- **Rectificativa flow:** on an issued invoice, "Rectificar" → choose a reason (required free text, plus a list of common causes) and a type: *diferencias* (default; copies the lines negated so the user can adjust them) or *sustitución* (new full lines; the original is shown as replaced). It is issued in series R and prints "Rectifica la factura 2026-014 de fecha dd/mm/aaaa. Motivo: …". The original gets `rectified_by_id`. **"Anular"** = a rectificativa por diferencias that negates every line.
- **Duplicate / presupuesto → factura:** creates a new draft with `source_id`, copies the lines, and refreshes the client snapshot.
- **Archive:** a sticky flag that hides the document from default lists. A filter "Mostrar archivadas" shows it. The data stays unchanged.
- **GDPR erasure of a client:** the client record is anonymised (name "Cliente suprimido", NIF, address, email and phone set to null, erased_at set). Drafts, quotes and delivery notes for that client have their client snapshot cleared. **Issued invoices and their snapshots are kept** (legal obligation, GDPR art. 17.3.b). The warning explains retention: 4 years under tax law (LGT art. 66–70) and 6 years for business records (Código de Comercio art. 30). Ajustes → "Datos fuera de plazo" lists issued invoices older than 6 years so the user can purge them by hand. The erasure syncs as a sticky flag.
- Portability: "Exportar todos mis datos" writes the plain `data.json` plus blobs as a ZIP, with a warning that it is not encrypted.

## 8. Phases and tasks (each task is one commit; update PROGRESO.md after each)

**Phase 0 — Base**
0.1 CLAUDE.md, PROGRESO.md, COMPLIANCE.md, PRIVACIDAD.md and ACCESIBILIDAD.md stubs, LICENSE (GPL-3.0), .gitignore · 0.2 `pnpm create tauri-app` (Svelte TS) and rename to opendocx, id `es.opendocx.app` · 0.3 Cargo workspace with `crates/core`, `crates/sync`, `crates/export` · 0.4 Vitest + cargo test smoke tests · 0.5 deny.toml + about.toml + npm licence script → THIRD_PARTY_LICENSES.md · 0.6 ci.yml (check, test, licences) · 0.7 app shell: 3 tabs, purple theme tokens, light/dark toggle, skip-link, aria-live toaster.
*Done when:* `pnpm tauri dev` opens the shell on Linux, both test suites pass, and the licence check passes.

**Phase 1 — Invoices on the PC**
1.1 core::money + shared fixtures (TS mirror) · 1.2 DB migrations v1 (all §4 tables) + sync columns + HLC · 1.3 immutability triggers + tests · 1.4 numbering: series, counters, lease, `issue()` + tests (duplicates, date order, year rollover) · 1.5 commands: settings/clients/catalogue CRUD · 1.6 first-run wizard (issuer, logo, IBAN validation, NIF/NIE/CIF validation) · 1.7 clients screen + autocomplete · 1.8 catalogue screen · 1.9 document editor (lines, units, IVA mode, IRPF, live totals) · 1.10 issue flow + confirmation dialog · 1.11 presupuesto/albarán + "Convertir en factura" + "Duplicar" · 1.12 rectificativa + anular · 1.13 documents list (filters: type, status, paid/pending with text and icon, archived) · 1.14 Typst invoice template (all RD 1619 fields, ISP/10 % legends, IBAN, due date) + tagged PDF · 1.15 built-in .docx export (real table headers, lang es-ES) · 1.16 output folder (Google Drive for desktop autodetect: `G:\Mi unidad`/`My Drive`, `~/Google Drive`; else Documentos/opendocx) · 1.17 lock (PIN) · 1.18 Verifactu notice + privacy screen in Ajustes · 1.19 tests: totals, numbering, docx export.
*Done when:* on Linux, the user can do wizard → client → invoice → issue → PDF + docx with correct totals; an issued invoice cannot be edited or deleted; no duplicate numbers are possible.

**Phase 2 — Word templates and reports**
2.1 docx import: load and preview with docx-preview · 2.2 run normalisation (merge split `w:r`) in a worker · 2.3 mapping UI: click text → bind field (number, date, client, lines row, totals) → write docxtemplater tags · 2.4 fill mapped template from the issued snapshot → .docx · 2.5 .dotx export (content-type rewrite) · 2.6 Typst style taken from the imported template (logo, colours, field order) for PDF; optional LibreOffice conversion on desktop · 2.7 opendocx JSON template export/import · 2.8 payment tracking: mark paid/pending, paid date, filters, overdue badge · 2.9 quarterly .xlsx (number, date, client, NIF, base, IVA, IRPF, total, status; totals row; T1–T4 picker) · 2.10 tests: template fill, xlsx columns.
*Done when:* an invented sample .docx template is imported, mapped and filled, and its layout is preserved in Word and LibreOffice; .dotx opens as a template; the xlsx report opens in LibreOffice Calc.

**Phase 3 — Phone and sync**
3.1 `tauri android init`, permissions (INTERNET, ACCESS_WIFI_STATE, CHANGE_WIFI_MULTICAST_STATE, CAMERA) · 3.2 responsive layout for "Facturas" (44 px targets, follows system font size) · 3.3 share plugin (Kotlin) · 3.4 device keys + devices table · 3.5 TCP server on desktop + firewall notice · 3.6 QR show (desktop) / scan (Android) + XXpsk3 pairing · 3.7 KKpsk2 sessions + protocol + merge rules + tests (two in-memory DBs) · 3.8 lease transfer UI + tests · 3.9 mDNS discovery + "Sincronizar" button + status text · 3.10 revocation + "Recuperar serie" · 3.11 backup export/import (Argon2id + XChaCha20-Poly1305) + tests (wrong password, tampered header) · 3.12 android-build CI job.
*Done when:* the APK builds in CI; pairing works over LAN; edits flow both ways; a lease transfer lets the phone issue `2026-00N` with no duplicate; a backup round-trips.

**Phase 4 — "Word y Excel": editor**
4.1 TipTap with StarterKit, underline, text-align, font family/size, line-height, lists, indent, link, image, table, code block · 4.2 ribbon (Inicio, Insertar, Diseño, Exportar) as accessible tablist/toolbars · 4.3 Markdown input rules · 4.4 continuous page view (A4 width, page-break guides) + header/footer fields · 4.5 spell-check: spellbook command + ProseMirror decorations, debounced · 4.6 find & replace, word count, undo/redo · 4.7 autosave (1.5 s idle) + recent list + backup folder rotation · 4.8 open .docx (mammoth), .txt, .md · 4.9 export .docx/.dotx (PAGE/NUMPAGES fields), HTML, PDF (TipTap JSON → Typst) · 4.10 "Trabajo de clase" one-click template (Arial if installed, else Liberation Sans; 12 pt; 1.5; justified; bold headings; header with author name; footer "página X de Y").
*Done when:* a class paper can be written, spell-checked and exported to docx and PDF with correct page numbering.

**Phase 5 — Extras and audit**
5.1 grid component (keyboard navigation, aria-grid) · 5.2 HyperFormula esES (SUMA, PROMEDIO, + − * /) · 5.3 number and currency formats · 5.4 xlsx/CSV open and export · 5.5 AI: key in keyring (desktop) or app-private storage (Android), consent dialog before each first send, "Corregir"/"Resumir" · 5.6 performance and polish · 5.7 full WCAG 2.2 AA + compliance audit, README with screenshots, release.yml.
*Done when:* release artifacts build in CI and COMPLIANCE.md is fully checked.

## 9. Compliance summary (full checklist in docs/COMPLIANCE.md)

- **RD 1619/2012 art. 6:** number + series, issue date, operation date if different, issuer and recipient name, NIF and address, description, quantity and unit price, base, VAT rate and amount (or ISP wording "Inversión del sujeto pasivo, art. 84.Uno.2º.f LIVA"; this text is configurable), total. Correlative numbering per series. Separate R series. Rectificativas identify the original and the reason (art. 15). IRPF and ISP are configurable, not hardcoded.
- **Verifactu (RD 1007/2023):** no claims and no submission to AEAT. Notice "opendocx genera plantillas. Consulta con tu gestor su uso para facturar." in Ajustes and the README. The words "certificado" and "homologado" never appear. A future module would plug in at `issue()` through a hook trait in crates/core.
- **GDPR/LOPDGDD:** local only; no telemetry; network used only for LAN sync and opt-in AI; encrypted sync and backups; PIN or biometric lock; export of all data; client erasure with a retention warning; PRIVACIDAD.md + screen in Ajustes; AI consent before sending.
- **Licences:** GPL-3.0-or-later; cargo-deny + npm checker fail CI on non-allowlisted licences (allow: MIT, Apache-2.0, BSD-2/3, ISC, MPL-2.0, Zlib, Unicode-3.0, OFL-1.1 for fonts, GPL-3.0, LGPL-3.0, CC0); THIRD_PARTY_LICENSES.md is generated; Arial is not bundled.
- **WCAG 2.2 AA:** keyboard only with visible focus (2.4.7/2.4.11); labels and inline errors (3.3.1–3.3.3); aria-live status messages (4.1.3); contrast 4.5:1 for text and 3:1 for UI in both themes (purple tokens checked); reflow at 200 % (1.4.4/1.4.10); targets ≥ 24 px (2.5.8), 44 px in "Facturas"; `prefers-reduced-motion`; status never shown by colour alone; tagged PDF; docx with real headings and table headers; axe-core in component tests; manual checks with Orca, NVDA and TalkBack.

## 10. Build and test commands

**Linux (Ubuntu 24.04 dev; release built on ubuntu-22.04 so glibc ≤ 2.35 runs on Debian 12)**
```
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
pnpm install
pnpm tauri dev
pnpm test            # vitest run
pnpm check           # svelte-check + tsc
cargo test --workspace
cargo deny check licenses && pnpm licenses:check
pnpm tauri build --bundles deb,appimage
```
**Windows 10/11** (verified by the user and in CI on windows-latest): install the MSVC Build Tools ("Desktop development with C++"), the WebView2 runtime (preinstalled on 11), Rust (rustup, msvc), Node 22 and pnpm. Then `pnpm install && pnpm tauri build --bundles nsis` → `src-tauri/target/release/bundle/nsis/opendocx_x.y.z_x64-setup.exe`. It is unsigned, so SmartScreen shows "Más información → Ejecutar de todos modos". The first sync shows the Windows firewall prompt; allow "Redes privadas".
**Android** (verified by the user and in CI): JDK 17, Android SDK (platform 34, build-tools), NDK r27; set `ANDROID_HOME` and `NDK_HOME`; `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android`; `pnpm tauri android init` (once) · `pnpm tauri android dev` (device over USB) · `pnpm tauri android build --apk --target aarch64` → sign with `apksigner` using a local keystore (never committed; CI uses a secret) → install with `adb install`.
