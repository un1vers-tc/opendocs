# opendocx — PLAN

Script for all remaining work. Requirements: `docs/SPEC.md` · state: `docs/PROGRESO.md` · full checklist: `docs/COMPLIANCE.md`. UI strings are Spanish (Spain); code, comments and commits are English. Licence: **GPL-3.0-or-later**.
opendocx produces templates and documents that the user reviews and issues. It is not certified invoicing software and sends nothing to AEAT. Every legal point below is the safest design we found; **the user's gestor confirms it**.
Tags: `(done)` built · `[CI]` verifiable only in GitHub Actions · `[user]` verified by the user on a real device (the dev container has no Android SDK, no Windows, no GitHub access).

## 0. Changes from the previous plan
1. Licence gate is one script, `scripts/licenses.mjs`, instead of cargo-deny + cargo-about + an npm checker: one tool, one allowlist (already decided in PROGRESO).
2. Numbering: one lease ("talonario") for all fiscal series instead of one per series and year; a forced recovery opens a **new series** instead of reusing numbers. The old recovery could create real duplicates and an unresolvable clash between two immutable invoices.
3. Quotes and delivery notes use per-device counters and need no lease, so the phone is useful offline on site.
4. Data model: lines embedded as `documents.lines_json` (a document is one row: atomic sync, one trigger); `series` table, `rectified_by_id` and the *sustitución* type removed.
5. Backup file uses the published **age** format instead of a hand-built Argon2id + XChaCha20 container: less custom construction, and it decrypts with the standard `age` tool.
6. Discovery: UDP broadcast probe + address QR instead of mDNS (mDNS needs an Android multicast lock, i.e. extra Kotlin).
7. `crates/sync` uses `std::net` threads, no tokio; sessions send a device-id prelude so the server can pick the peer's key.
8. No OS keyring: secrets live in a local-only table. The DB is plaintext anyway, and the keyring adds a D-Bus build risk on Linux.
9. Word-template import ships in two steps: pre-tagged .docx first (low risk), click-to-map UI second.
10. Added what was missing: GDPR export/erase tasks, Android Auto Backup off, listener closed when nothing is paired, joining rules for two initialised devices, questions for the gestor. Removed: in-app purge of old invoices (SPEC: never deleted).
11. Phase 3 review: QR read in the web view with jsQR instead of the barcode-scanner plugin (ML Kit is proprietary and reports to Google); `src-tauri/gen/android` committed with marked edits instead of regenerated in CI; a restored device never continues the old series (the «No he emitido ninguna factura después de esta copia» option is dropped).
12. Phase 5 review (DOUBTs decided by the architect, REVIEW-phase5): (a) **AppImage kept and made compliant** (the user's targets include it; only the user may change them): it bundles GTK/WebKitGTK and other LGPL/GPL libraries of the Ubuntu 22.04 build machine, so `release.yml` maps every file in it to its Ubuntu package (dpkg database; the job fails on any other file), rebuilds it with `usr/share/doc/opendocx/APPIMAGE-LICENSES.txt` (copyright files + full licence texts + exact source versions) and publishes next to it that file and `…AppImage-sources.tar` (the exact Ubuntu source packages: `apt-get source`, `pull-lp-source` for replaced versions); `scripts/appimage-licenses.mjs`. The AppImage runtime (type2-runtime, with libfuse LGPL-2.1 and others linked statically) is pinned in `scripts/appimage-runtime.json` (URL + sha256 of the runtime and of the exact source archive of it and of each linked library); release.yml puts that runtime in place of linuxdeploy's and adds those sources and their licence texts to `…AppImage-sources.tar` and APPIMAGE-LICENSES.txt; the `check` job stops the release while the pin is incomplete (to fill once [user]). The release also runs CI's tests first (M3). (b) The licence gate lists but does not gate crates that `cargo metadata --filter-platform` shows are never built for any opendocx target (today `webpki-root-certs`, WebAssembly only); condition: a test keeps `BUILT_TARGETS` equal to the workflow targets. (c) .xlsx/CSV import runs in the web view with PizZip and our own CSV parser instead of calamine/csv (number formats need `styles.xml`); same zip limits as .docx, DTDs refused. (d) AI on Android trusts the system CA folders (`/apex/com.android.conscrypt/cacerts`, then `/system/etc/security/cacerts`), failing closed; user-installed CAs are not trusted; revisit with `rustls-platform-verifier` if its Android init becomes acceptable [user].

## 1. Architecture and stack decisions

| Area | Decision | Reason (one line) |
|---|---|---|
| Shell | Tauri v2 (Rust 1.97) | One codebase builds the APK, the NSIS .exe, the .deb and the AppImage with a small binary (AppImage licences and sources, §0.12). |
| Frontend | Svelte 5 (runes) + Vite + TypeScript strict, no SvelteKit, no router library (state-based views) | Small runtime, little boilerplate, readable for a student, fine in Android WebView. |
| Logic | Business rules in Rust (`crates/core`); TS only for UI and live preview | Numbering, immutability and money live in one place and are covered by `cargo test`. |
| Storage | SQLite via `rusqlite` (bundled), WAL, `foreign_keys=ON`, opened only from Rust | Transactions make numbering atomic; triggers enforce immutability; works on Android. |
| DB location | `app_data_dir()/opendocx.sqlite3`; `VACUUM INTO` snapshot before each migration (keep 3) | Outside the repo; a failed migration never loses invoices. |
| At rest | DB plaintext inside the OS profile / Android sandbox; sync and backups always encrypted; optional PIN (UI lock, Argon2id hash); Android Auto Backup disabled | SQLCipher adds OpenSSL/NDK build pain; documented honestly in PRIVACIDAD.md. |
| Secrets | Local `secrets` table (device private key, per-peer PSK, AI key); never synced, exported or backed up | Same protection level as the DB; no extra dependency. |
| Money | `i64` cents; quantities `i64` milli-units (3 dp); rates in basis points (2100 = 21 %) | No floats in stored or computed amounts. |
| Rounding | Half away from zero, symmetric for negatives | Usual commercial rounding (Excel `REDONDEAR`); rectificativas round the same way. |
| Formulas | line = round(qty_milli × price_cents / 1000); base = Σ lines; IVA = round(base × iva_bp / 10000); IRPF = round(base × irpf_bp / 10000); total = base + IVA − IRPF | One rate per invoice, tax computed once on the base: no per-line drift. |
| TS mirror | `src/lib/money.ts`, same algorithm (guard ≤ 2^53) | `tests/fixtures/money.json` runs in both Vitest and cargo test. |
| PDF | Typst embedded in Rust; document data passed as a JSON input, never interpolated into markup | Pure Rust (Android has no `print()`); tagged PDF; user text cannot inject Typst code. |
| DOCX | Built in the WebView with `docx` (npm), saved through a Rust command | One generator serves both tabs and runs on Android. |
| Sync | TCP (`std::net`, one session at a time) + Noise (`snow`); desktop is the server, phone the client | Published protocol and library, mutual authentication, no certificates, no async runtime to debug. |
| Discovery | Last known addresses → UDP broadcast probe (unicast reply) → re-scan an address QR / paste | No cloud, no multicast lock, nobody types an IP. |
| Backup | ZIP encrypted with **age** (passphrase mode) | Published format; no custom header, nonce or AAD handling. |
| Numbering | Single transferable lease for fiscal series; per-device counters for quotes/delivery notes (§5) | Exactly one writer per counter: duplicates are impossible by construction. |
| Network policy | CSP `default-src 'self'`, no remote assets; sockets only in `crates/sync` and the opt-in AI command; minimal Tauri capabilities | Privacy by default is enforced, not just promised. |
| Releases | Fixed `identifier` `es.opendocx.app` and `productName` (they also name `app_data_dir`); APK always signed with the same user-owned release keystore (`apksigner` after the build, never Gradle signing config); `gen/android` committed with marked edits (docs/ANDROID.md); strictly increasing `version` → Android `versionCode`; NSIS and .deb upgrade in place; no updater plugin | Each release installs over the previous one and keeps its data; no network beyond LAN sync and opt-in AI. |
| Formats | One `es.ts`; `Intl` es-ES with `useGrouping:"always"` (`1.234,56 €`), dates dd/mm/aaaa; inputs accept `,` and `.` | Spanish conventions; no parsing surprises. |

## 2. Libraries (all GPL-3.0-compatible; gate: `pnpm licenses:check`)

| Purpose | Package | Licence |
|---|---|---|
| App shell, dialogs, files, open folder | tauri 2, @tauri-apps/api, tauri-plugin-dialog, -fs, -opener | MIT OR Apache-2.0 |
| QR scan (Android) | jsQR in the web view (`getUserMedia`, lazy-loaded; CAMERA permission) | Apache-2.0 |
| Backup files on the phone (`content://` save/open) | tauri-plugin-fs, mobile only, used from Rust | MIT OR Apache-2.0 |
| Optional biometric unlock (3.14, not scheduled) | tauri-plugin-biometric (official) | MIT OR Apache-2.0 |
| Share sheet (Android, follow-up) | in-repo Kotlin plugin `plugins/share` (ACTION_SEND + FileProvider) | GPL-3.0-or-later (ours) |
| UI | svelte 5, vite, typescript, svelte-check, @lucide/svelte (icons) | MIT / MIT / Apache-2.0 / MIT / ISC |
| SQLite | rusqlite (`bundled`), rusqlite_migration | MIT / Apache-2.0 |
| IDs, time, JSON | uuid (v7), time, serde, serde_json | MIT OR Apache-2.0 |
| PDF | typst, typst-pdf, typst-assets (wrapper `typst-as-lib`, or our own `World` impl if it lags) | Apache-2.0 (wrapper MIT) |
| docx / dotx export | `docx` (npm); dotx = same bytes + content-type rewrite | MIT |
| Fill imported template | docxtemplater (open-source core) + pizzip (also used for the dotx rewrite) | MIT; MIT OR GPL-3.0 |
| docx preview for mapping | docx-preview | Apache-2.0 |
| docx → editor, Markdown, sanitise | mammoth, markdown-it, DOMPurify | BSD-2-Clause, MIT, MPL-2.0 OR Apache-2.0 |
| xlsx export / xlsx + CSV import | rust_xlsxwriter (Rust) / PizZip + DOMParser and our CSV parser in the web view (§0.12) | MIT OR Apache-2.0 / MIT OR GPL-3.0 |
| Spreadsheet formulas | HyperFormula + `esES` pack (SUMA, PROMEDIO), lazy-loaded | GPL-3.0-only (the shipped bundle is then GPL-3.0; our source stays -or-later) |
| Rich-text editor | TipTap 3 core + MIT extensions only (no Pro/Cloud), ProseMirror | MIT |
| Spanish spell-check | spellbook (Rust, Hunspell-compatible) + es_ES dictionary (rla-es) | MPL-2.0; GPL-3.0+/LGPL-3.0+/MPL-1.1 |
| QR generation | qrcode (Rust → SVG) | MIT OR Apache-2.0 |
| Sync channel | snow, default pure-Rust resolver (`Noise_XXpsk3` / `Noise_KKpsk2`, 25519, ChaChaPoly, BLAKE2s) | Apache-2.0 OR MIT |
| KDF, hash, PIN, RNG | hkdf, sha2, argon2 (RustCrypto), getrandom, zeroize | MIT OR Apache-2.0 |
| Backup | age (passphrase/scrypt), zip | MIT OR Apache-2.0; MIT |
| AI (Phase 5, feature `ai`, on by default) | reqwest + rustls with the `ring` provider (no OpenSSL, no aws-lc); Android roots from the system CA folders (§0.12) | MIT OR Apache-2.0; ring Apache-2.0 AND ISC |
| Fonts bundled | Liberation Sans, Serif, Mono 2.x (metric-compatible with Arial, Times New Roman, Courier New) | SIL OFL-1.1 |
| Tests | vitest, @testing-library/svelte, jsdom, axe-core; cargo test | MIT, MIT, MIT, MPL-2.0 |

- **Allowlist:** MIT, Apache-2.0 (also WITH LLVM-exception), BSD-2/3-Clause, ISC, 0BSD, Zlib, BSL-1.0, MPL-2.0, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, Unlicense, LGPL-2.1+/3.0, GPL-3.0-only/-or-later, OFL-1.1 (fonts), CC-BY-4.0 (data in dev dependencies only). `OR` passes if one side is allowed, `AND` only if all are. Anything else fails, including the OpenSSL licence; manual overrides need a written reason in the script.
- **Rejected:** SheetJS (current builds only on its CDN), pdfmake/jsPDF (no tagged PDF), TipTap Pro (proprietary), SQLCipher, tokio, mdns-sd, keyring, cargo-deny/cargo-about, proptest, tauri-plugin-updater (no network auto-update), tauri-plugin-barcode-scanner (bundles Google ML Kit: proprietary, sends usage data).

## 3. Repository layout

```
/                    CLAUDE.md README.md LICENSE THIRD_PARTY_LICENSES.md .gitignore Cargo.toml package.json pnpm-lock.yaml
                     index.html vite.config.ts tsconfig.json svelte.config.js vitest.config.ts
docs/                SPEC PLAN PROGRESO COMPLIANCE PRIVACIDAD ACCESIBILIDAD PRUEBAS-DISPOSITIVO REVIEW-phaseN FABLE-N
scripts/licenses.mjs pnpm licenses + cargo metadata -> THIRD_PARTY_LICENSES.md; exits 1 on a non-allowlisted licence
scripts/sign-apk.sh  zipalign + apksigner with the release keystore named in git-ignored `keystore.properties`
scripts/check-apk.sh application id, versionCode, Auto Backup off, allowed permissions · android-version.mjs (versionCode)
src/main.ts          mounts App, calls initTheme()
src/app/             App.svelte (tabs "Facturas y albaranes" | "Word y Excel" | "Ajustes"), lock screen
src/lib/ui/          theme.css theme.svelte.ts toast.svelte.ts Toaster Tabs ThemeToggle Field Button Dialog Combobox Table
src/lib/api/         typed invoke() wrappers, one file per command group
src/lib/i18n/es.ts   every UI string
src/lib/             money.ts format.ts validate.ts
src/features/        facturas/ (wizard clients catalogue documents payments reports templates export)
                     editor/ (tiptap ribbon spell export)  hoja/ (grid formulas io)
                     sync/ (pairing devices backup)  ajustes/ (issuer taxes privacy accessibility ai)
src-tauri/           thin command layer: lib.rs commands/*.rs sync.rs backup.rs tauri.conf.json capabilities/ icons/
  gen/android/       committed Android project; opendocx edits marked `opendocx:` (docs/ANDROID.md)
  resources/         fonts/Liberation*.ttf  dict/es_ES.{aff,dic}  typst/{factura,editor}.typ
crates/core/         model money validate db (migrations, triggers) numbering hlc gdpr — no Tauri dependency
crates/sync/         identity pairing channel protocol merge lease backup
crates/export/       pdf (Typst) xlsx (report, sheet io) spell
plugins/share/       Android share plugin (Kotlin) — follow-up, not built yet
tests/fixtures/      money.json, numbering cases, invented sample template .docx
.github/workflows/   ci.yml (check, test, licences, deb) · android.yml (APK build + check-apk; signing job, REVIEW-phase3 M6) · release.yml (deb on ubuntu-22.04, NSIS on windows-2025, signed APK through android.yml, draft release)
```
Cargo workspace: `crates/*` + `src-tauri`. Never committed: `/data`, `*.opendocx-backup`, `.env`, `*.keystore`, `*.jks`, `*.idsig`, `keystore.properties`, `*.sqlite3*`, `exports/`, real logos. `src-tauri/gen/android` is committed (generated by Tauri CLI 2.13, then edited: Auto Backup and device transfer off, CAMERA, targetSdk 36, insets); CI builds it as is and never runs `tauri android init`. After a CLI update, regenerate aside and re-apply the `opendocx:` edits.

## 4. Data model (SQLite, migrations in `crates/core`)

**Sync columns on every synced table:** `id TEXT PK` (UUIDv7) · `hlc TEXT` (hybrid logical clock `ms13-ctr4-dev8`, string-sortable) · `local_seq INTEGER` (bumped by the single write helper on every local write or applied remote change) · `deleted INTEGER` (tombstone).

| Table | Fields | Sync |
|---|---|---|
| settings | key, value_json. Keys: `installation_id`; `issuer.*` (legal_name, nif, address, postal_code, city, province, phone, email, iban, logo_blob); `tax.*` (iva_general_bp 2100, iva_reducido_bp 1000, irpf_options_bp [0,100,700,1500], irpf_default_bp 0, isp_legend, reducido_note); `invoice.*` (payment_terms_days, footer_note); `device_registry` (id → name, tag) | LWW per key |
| clients | name, nif, address, postal_code, city, province, country (ES), email?, phone?, notes?, erased_at? | LWW per row |
| catalogue_items | description, unit (`m2`/`ml`/`h`/`ud`), unit_price_cents, active | LWW per row |
| documents | kind (`factura`/`rectificativa`/`presupuesto`/`albaran`), status (`borrador`/`emitida`), series_code, year, number, display_number, issue_date, operation_date?, due_date?, client_id, client_snapshot_json, issuer_snapshot_json, iva_mode (`general`/`reducido`/`isp`), iva_bp, irpf_bp, **lines_json** [{position, catalogue_item_id?, description, quantity_milli, unit, unit_price_cents, amount_cents}], base_cents, iva_cents, irpf_cents, total_cents, legal_text, notes, payment_status (`pendiente`/`pagada`), paid_at?, rectifies_id?, rectification_reason?, source_id?, template_id?, archived, issued_at, issued_by_device, content_hash | per kind (§6) |
| series_counters | id = `series_code:year`, series_code, year, last_number, last_issue_date | max-merge |
| lease | single row `fiscal`: holder_device, epoch, series_suffix ("" or recovery code) | higher epoch wins |
| templates | name, kind (`builtin`/`docx_import`), source_blob, tagged_blob, style_json (accent colour, font, logo position), is_default | LWW per row |
| blobs | hash (SHA-256, PK), mime, size; bytes in `app_data/blobs/<hash>` | union |
| audit_log | at, device, action (`issue`/`rectify`/`archive`/`erase_client`/`lease_transfer`/`lease_recover`/`restore`/`pair`/`revoke`), entity_id, details_json; append-only | union |
| device_settings | theme, font_scale, pin_hash, pin_recovery_hash, auto_lock_min, output_dir, author_name, ai_endpoint, ai_model, ai_consent_host, ai_consent_at, last_backup_at | local |
| devices | device_id, name, platform, tag, static_pubkey, paired_at, last_addrs, last_seen_at, revoked_at | local |
| secrets | name, value (device private key, `psk:<device_id>`, `ai_api_key`) | local |
| sync_state / sync_quarantine / recent_docs | peer watermark, last_sync_at, last_error / rejected remote rows + reason / path, title, kind, opened_at | local |

- Sync, backup and "export all data" read an explicit allowlist of the synced tables; local tables can never leak.
- `content_hash` = SHA-256 of the canonical JSON of the fiscal fields. It is a sync integrity check only: never chained, never shown as a compliance feature.
- File formats: template/document `.opendocx.json` `{format:"opendocx-template"|"opendocx-document", version:1, …}` (logo only if the user ticks it); Tab 2 document `.odoc` (JSON: TipTap doc, header, footer, page settings); spreadsheets are plain .xlsx/.csv.

## 5. Offline numbering (never duplicated, correlative per series)

| Option | Duplicates | Correlative | Keeps `2026-001` | Offline issuing |
|---|---|---|---|---|
| A. Series per device | none | yes | PC only | both devices |
| B. Range reservation (PC 1–499, phone 500–999) | none | **no** (gaps, dates out of order) | broken | both |
| C. One fixed issuing device | none | yes | yes | one device, never the other |
| **D (chosen). C with a transferable lease, the "talonario"** | none | yes | yes | whichever device holds it |

**Rule: every counter has exactly one writer at any time.**

| Series code | Documents | Visible number | Writer |
|---|---|---|---|
| `F` | facturas | `2026-001` | talonario holder |
| `R` | rectificativas | `R-2026-001` | talonario holder |
| `F`/`R` + recovery code | after a forced recovery | `B-2026-001`, `RB-2026-001` | new holder |
| `P`, `A` + device tag | presupuestos, albaranes | `P-2026-001`, `A-2026-001` (first device); `PM-2026-001` (device tagged `M`) | that device only, no lease |

- Counters are per `(series_code, year)` and restart each year; numbers past 999 just grow (`2026-1000`).
- **`issue()`** is one SQLite transaction: this device holds the lease → mandatory fields present → `issue_date` ≤ today, its year = series year, and ≥ `last_issue_date` → `n = last_number + 1` → freeze snapshots, totals, `display_number`, `content_hash` → `status = emitida` → audit_log. `UNIQUE(series_code, year, number)` is the last guard. Drafts have no number and can be written on any device.
- **First run:** the device that completes the wizard creates `installation_id` and the lease (epoch 1, itself). A device that joins by pairing never gets the lease implicitly.
- **Transfer** ("Traer el talonario a este dispositivo"): only inside a live authenticated session, after both sides have exchanged all changes. The holder commits (`holder = requester`, `epoch + 1`) and then sends the lease and fiscal counters. If the link drops, the row arrives at the next sync. Worst case nobody holds it for a while; two holders are impossible.
- **Not the holder:** "Emitir" explains "El talonario está en «PC de casa»". If the peer is reachable, one confirmation syncs, transfers and issues. If not, the document stays a draft marked "lista para emitir" and can be shared as a PDF watermarked "BORRADOR — sin validez como factura".
- **Forced recovery** ("Recuperar el talonario", holder lost or broken): typed confirmation, the lost device is revoked, `epoch + 1`, and `series_suffix` becomes a new recovery code (next letter B, C, … skipping A/P/R, plus this device's tag). The old series is closed and never continued, so invoices the lost device issued without syncing cannot collide. The suffix is sticky. A return to the plain series at a year change (once the lost device is re-paired or confirmed gone) is not built yet (REVIEW-phase3 L13): until then the recovery series simply continues, which is legal.
- **Restore from backup** creates a new device identity and tag and grants no lease. To issue: re-pair and transfer from the live holder, or forced recovery (new series). The same series never continues after a restore: the app cannot check that no invoice was issued after the copy, and one wrong answer would duplicate a number (decided at REVIEW-phase3; the old "No he emitido…" option is dropped).
- **Merge:** lease → higher epoch wins whole row (equal epoch with different holders: lower device_id holds, the other stops issuing; their series codes differ, so no collision). Counters → `max(last_number)`, `max(last_issue_date)`.
- Device tags are allocated by the pairing server from `device_registry` and never reused. A restored registry may miss devices paired after the copy, so a restore first reserves the next 8 free tags (`reserved:<n>`, handed back only to the device that already has that tag) and then takes its own (REVIEW-phase3 H1). Supported topology: one PC with the phones paired to it.
- Separate series are the safest reading of art. 6.1.a RD 1619/2012 for correctives and for recovery; the gestor confirms both.

## 6. Sync design

**Scope and roles.** Only "Facturas" data syncs; Tab 2 files never do. The desktop listens on TCP 47615 (falls back to a random port) only while the app is open **and** a device is paired or a pairing dialog is open. It accepts private-range peers only (RFC 1918, link-local, loopback), one session at a time, 10 s handshake timeout, 60 s pause after 5 failed handshakes. Any device can be the client.

**Pairing (QR).**
1. PC "Vincular móvil": token `T` (32 random bytes, single use, 5 min, "Generar otro código") shown as a QR and as copyable text: `opendocx://pair?v=1&h=<ip[,ip]>&p=<port>&t=<b64url T>&k=<b64url PC static key>&n=<name>`. Pasting the text is the no-camera path (accessibility, PC ↔ PC).
2. The client connects with `Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s`, `psk = HKDF-SHA256(salt="opendocx", ikm=T, info="pair-v1")`, and aborts unless the server's static key equals `k`.
3. Inside the channel both exchange device_id, name, platform and installation_id; the server assigns the tag and asks "¿Vincular «Móvil de …»?". Long-term key `S = HKDF-SHA256(salt=handshake_hash, ikm=T, info="sync-v1")`. Each side stores `S` and the peer's static key; `T` is wiped.
4. Joining rule: a client with a different `installation_id` may join only if it has no issued factura/rectificativa; it then adopts the server's installation and lease. Otherwise pairing is refused with a plain explanation.
- Static X25519 keys are generated on first run with snow's key generator.

**Sessions.** Clear prelude `{v, client device_id}` (also fed to Noise as prologue), then `Noise_KKpsk2_25519_ChaChaPoly_BLAKE2s` with the stored static keys and `psk = S`. Unknown, revoked or wrong-key peers fail the handshake. Frames: `u16` length + ciphertext ≤ 65535 bytes; larger messages are chunked. The phone syncs on app open, on resume, every 2 min in the foreground and on "Sincronizar"; status is text ("Sincronizado hace 2 min" / "Sin conexión con el PC").

**Protocol (JSON messages).** `HELLO{device_id, installation_id, schema_version, app_version}` (schema mismatch → "Actualiza opendocx en los dos dispositivos") → `CHANGES{rows with local_seq > peer watermark}` in batches, both ways → `ACK{watermark}` → optional `LEASE_REQUEST`/`LEASE_GRANT` → `BLOB_GET{hash}`/`BLOB` → `BYE`. Each batch is applied in one transaction; the HLC becomes max(local, received). Remote rows pass the same triggers as local writes; rejected rows go to `sync_quarantine` and raise a visible alert.

| Entity | Conflict rule |
|---|---|
| settings | LWW per key by HLC (tie: device_id); `device_registry` merges by union |
| clients, catalogue_items, templates | LWW per row; a tombstone beats an older edit; `erased_at` is sticky |
| drafts, presupuestos, albaranes | Whole-document LWW (lines travel inside the row); a tombstone beats an older edit |
| issued facturas / rectificativas | Insert-only. Later changes limited to payment_status + paid_at (LWW) and archived (sticky true). Same id with a different `content_hash`, or same number with a different id → quarantine + alert, issuing blocked until the user reads it |
| series_counters | `max(last_number)`, `max(last_issue_date)` |
| lease | Higher epoch wins (§5) |
| audit_log, blobs | Union |

**Revocation.** "Dispositivos vinculados" → "Desvincular": set `revoked_at`, delete `S` and the peer key; later handshakes fail; re-pairing needs a new QR. If that device held the talonario, offer forced recovery. The UI says plainly that data already on a lost phone cannot be wiped remotely (advise screen lock + PIN).

**Backup file `.opendocx-backup`** ("Exportar copia" / "Importar copia").
- Content: ZIP{`manifest.json` (format 1, app_version, schema_version, created_at, installation_id, last numbers), `data.json` (all synced tables), `blobs/<hash>`}, encrypted as one **age** passphrase file (scrypt + ChaCha20-Poly1305). Work factor fixed at 2^16 (≈ 64 MiB, safe on a phone); import refuses factors above 2^18 and plaintext above 64 MiB.
- Password: ≥ 10 characters, show/hide toggle, paste allowed, never stored, strength hint ("tres palabras"); the hint example and common passwords are refused (REVIEW-phase3 M5). Wrong password or damage → "Contraseña incorrecta o archivo dañado".
- Import: "Fusionar" (sync merge rules, same quarantine reasons as sync; refused across installations) or "Restaurar" (replace, typed confirmation, pre-restore snapshot; this device's client erasures are re-applied; pairings start empty and peers are told which identity it replaces). Neither grants the lease (§5).
- Reminder after 30 days without a backup. Fallback if `age` cannot be built for Android or pinned to that work factor: Argon2id (64 MiB, t=3) + XChaCha20-Poly1305 with the header as AAD.

## 7. Immutability and data lifecycle

- **Issued facturas and rectificativas** are never edited or deleted. `BEFORE UPDATE` aborts when any column other than payment_status, paid_at, archived, hlc, local_seq changes, when status leaves `emitida` or when `deleted` is set; `BEFORE DELETE` aborts. The Rust API has no edit path, and sync goes through the same triggers.
- **Drafts** are editable and deletable (tombstone). **Presupuestos and albaranes** get their number on "Finalizar", stay editable (not fiscal documents) and deletable; numbers are never reused.
- **Rectificativa** (series R, lease required), by differences only: "Anular factura" negates every line; "Corregir importes" starts from the negated lines for editing. Reason is mandatory (common causes + free text). Prints "Rectifica la factura 2026-014 de fecha dd/mm/aaaa. Motivo: …". The original shows "Rectificada por R-2026-003" through a query on `rectifies_id`. After "Anular", offer "Crear una factura nueva a partir de esta".
- **Duplicar / Convertir presupuesto en factura:** new draft with `source_id`, copied lines, fresh client snapshot.
- **Archive:** sticky flag that hides the document from default lists ("Mostrar archivadas"); data unchanged.
- **GDPR erasure** ("Borrar datos de un cliente"): the client row is anonymised ("Cliente suprimido", other fields null, `erased_at`); snapshots in drafts, quotes and delivery notes are cleared; **issued invoices keep their data** (legal-obligation exception, GDPR art. 17.3.b). The warning names the usual retention periods (4 years tax, 6 years Código de Comercio; gestor confirms) and says older backup files and exported PDFs still hold the data. Erasure syncs as a sticky flag.
- **No in-app purge** of issued invoices (SPEC: never deleted). Ajustes shows how many are older than 6 years; storage limitation after retention is an open point for the gestor.
- **Portability** ("Exportar todos mis datos"): unencrypted folder, in a place the user picks (Google Drive warning), with `data.json`, `logo-<hash8>.png` and `plantillas/*.docx`; warning before saving.
- **Verifactu seam:** `IssueHook` trait called inside `issue()` (no-op today); a future module would be a separate crate.

## 8. Phases (one task = one commit + PROGRESO.md update; every phase ends with the architect review → `docs/REVIEW-phaseN.md`, serious issues fixed, COMPLIANCE.md ticked)

**Phase 0 — Base**
- 0.0 agents, SPEC.md, LICENSE, .gitignore, COMPLIANCE.md, first PLAN.md (done) · 0.1 CLAUDE.md, PROGRESO.md (done)
- 0.2 Tauri v2 + Svelte 5 + Vite + TS base (done) · 0.3 Cargo workspace `crates/{core,sync,export}` + smoke tests (done)
- 0.7a shell files `src/lib/ui/{theme.css,theme.svelte.ts,toast.svelte.ts,Toaster.svelte}`, `src/lib/i18n/es.ts` (done)
- 0.7b remove the inline `<script>` from `index.html`; `src/main.ts` (calls `initTheme()`), `src/vite-env.d.ts` (done)
- 0.7c `src/app/App.svelte`, `src/lib/ui/{Tabs,ThemeToggle}.svelte`, `src/lib/api/app.ts`, stubs `FacturasHome`, `EditorHome`, `Ajustes`; skip link (done)
- 0.4 Vitest setup; `contrast.test.ts` (parses theme.css with its purple primary colour, demands 4.5:1 / 3:1 in both themes), `Tabs.test.ts` (arrows, Inicio/Fin)
- 0.5 `scripts/licenses.mjs` + `licenses:check` script + generated THIRD_PARTY_LICENSES.md (done)
- 0.8 CSP + minimal capabilities in `tauri.conf.json`; `identifier` `es.opendocx.app` and `productName` fixed for good (Tauri's warning about the `.app` suffix only concerns macOS, not a target); `keystore.properties` added to `.gitignore` · 0.9 stubs PRIVACIDAD.md, ACCESIBILIDAD.md, README.md (with the Verifactu notice) (done)
- 0.6 `.github/workflows/ci.yml` (pnpm check, test, cargo test, licences) [CI] (done)
- *Done when:* `pnpm check && pnpm test && pnpm build`, `cargo test --workspace` and `pnpm licenses:check` pass; `pnpm tauri dev` shows the three tabs with a working theme toggle.

**Phase 1 — Invoices on the PC (most important)**
- 1.1 `core::money` + `tests/fixtures/money.json` + `src/lib/money.ts` mirror (both suites)
- 1.2 `core::validate`: NIF/NIE/CIF, IBAN mod 97 (+ TS mirror for inline errors)
- 1.3 `core::db`: open, pragmas, migration v1 (all §4 tables), write helper (hlc, local_seq), pre-migration snapshot
- 1.4 `core::numbering`: counters, lease row, `issue()` + tests (correlative, date order, year rollover, non-holder refused, unique guard)
- 1.5 immutability triggers + tests (edit/delete refused; payment and archive allowed)
- 1.6 commands + `lib/api` wrappers for settings, clients, catalogue; error codes mapped to Spanish messages
- 1.7 UI kit: Field (label, hint, inline error via `aria-describedby`), Button, Dialog (native `<dialog>`), Combobox, Table + one axe test
- 1.8 first-run wizard: issuer data, logo (resized in a canvas), IBAN/NIF checks, default IRPF, output folder proposal
- 1.9 Facturas home: "Nueva factura" first and largest (plus icon as SVG), then Presupuesto, Albarán, Clientes; recent documents
- 1.10 clients screen + autocomplete combobox · 1.11 catalogue screen
- 1.12 document form: client, lines (catalogue pick, quantity, unit, price), IVA mode, IRPF, dates, due date, notes; live totals; draft autosave
- 1.13 issue flow: pre-issue check of mandatory fields, confirmation showing the number, announcement "Factura 2026-001 emitida"
- 1.14 documents list: filters (type, status, paid/pending as text + icon, archived), archive, mark paid/pending
- 1.15 presupuesto + albarán ("Finalizar"), "Convertir en factura", "Duplicar"
- 1.16 rectificativa: "Anular factura", "Corregir importes"
- 1.17 `crates/export` PDF: bundled fonts, `factura.typ` fed by JSON, every RD 1619 field, ISP / 10 % legends, IBAN, due date, title + `lang: es`, tagged
- 1.18 built-in .docx export (heading styles, table header row, es-ES) + Vitest that unzips and asserts
- 1.19 output folder: chooser, Google Drive for desktop detection (`<letter>:\Mi unidad`, `My Drive`, `~/Google Drive`; else Documentos/opendocx) with the note "Esta carpeta se sincroniza con Google", "Abrir carpeta"
- 1.20 Ajustes: issuer, tax options (rates, IRPF list, ISP legend), Verifactu notice, privacy screen, text size
- 1.21 PIN lock: Argon2id hash, recovery code, auto-lock, paste allowed
- 1.22 "Preguntas para tu gestor" section in README.md and COMPLIANCE.md (§9)
- *Done when:* on Linux, wizard → client → invoice → issue → PDF + .docx with correct totals; an issued invoice cannot be edited or deleted; corrective invoices reference the original; money, numbering and docx tests pass.

**Phase 2 — Word templates, payments, report**
- 2.1 template model + style form (accent colour, font, logo position) applied to Typst and the built-in .docx
- 2.2 import a pre-tagged .docx (documented tags `{numero}`, `{cliente_nombre}`, `{#lineas}…{/lineas}`, …; report of missing tags)
- 2.3 fill the tagged template from the issued snapshot → .docx + test with the invented fixture
- 2.4 → moved to 5.11 (decided at the phase 2 review: pre-tagged templates plus the documented tags and example cover the need)
- 2.5 .dotx export for built-in and imported templates (content-type rewrite) + test
- 2.6 → moved to 5.12 · 2.7 → moved to 5.13 (the built-in PDF already works for every document)
- 2.8 payment tracking: paid date, overdue badge (text + icon), filters
- 2.9 quarterly .xlsx: T1–T4 picker; número, fecha, cliente, NIF, base, IVA, IRPF, total, estado; rectificativas as negative rows; totals row; test
- 2.10 "Exportar todos mis datos" + "Borrar datos de un cliente" with the retention warning + test
- *Done when:* the invented template is imported, filled and still looks the same in LibreOffice (Word: [user]); .dotx opens as a template; the report opens in Calc; erasure keeps issued invoices.

**Phase 3 — Phone and sync** (container-testable tasks first)
- 3.1 `sync::identity`: device keys, `devices` and `secrets` access · 3.2 pairing payload + QR SVG + XXpsk3 handshake (loopback test)
- 3.3 KKpsk2 session, prelude, framing, timeouts; tests: unpaired, revoked and wrong-PSK peers fail
- 3.4 change feed + apply + merge rules per entity; tests with two temporary DBs over loopback
- 3.5 lease transfer, forced recovery, joining rule; tests: dropped link never gives two holders; recovery series cannot collide
- 3.6 backup export/import (age); tests: wrong password, truncated file, oversized work factor, merge refused across installations
- 3.7 desktop UI: "Vincular móvil" (QR + copy/paste code), devices list, "Desvincular", "Sincronizar", status text, firewall note
- 3.8 listener lifecycle, UDP probe discovery, address QR, auto-sync triggers
- 3.9 phone layout for "Facturas": one column, 44 px targets, rem units (follows Android font size), bottom actions
- 3.10 talonario UI: holder shown on the home screen, "Traer el talonario", "lista para emitir" drafts, draft-watermarked PDF
- 3.11 "Exportar copia" / "Importar copia" screens (password, Fusionar / Restaurar, "Compartir" on the phone, file picker), backup reminder + "Restaurar" flow texts
- 3.12 Android project committed in `gen/android`, QR read with jsQR in the web view (CAMERA), targetSdk 36 (37+ needs the local-network permission), Auto Backup off, checked by `check-apk.sh` (done) [CI][user]
- 3.13 save/open backup copies with the system file screens (dialog + fs plugins) (done); share plugin (Kotlin) + "Compartir" is a follow-up [user]
- 3.14 optional biometric / device-credential unlock — not done, not scheduled [user]
- 3.15 release signing: keystore generated once on the user's machine (`keytool`, outside the repo, backed up, never committed); git-ignored `keystore.properties` read by `scripts/sign-apk.sh` (zipalign + apksigner, same key forever); Android CI job signs from secrets (base64 keystore + passwords); one COMPLIANCE.md §5 line for it [CI][user]
- 3.16 `docs/PRUEBAS-DISPOSITIVO.md`: step-by-step checks for pairing, sync, share, TalkBack, system font size, update N → N+1 installs over and keeps data (a debug build has another key: uninstall it before real use) [user]
- 3.17 REVIEW-phase3 fixes: H1 and M1–M4 before the phase closes; M5–M7 before an APK is shared
- *Done when:* two DBs sync both ways over loopback with every sync test green; a backup round-trips; [CI] the APK builds signed with the release key; [user] QR pairing on real Wi-Fi works and the phone issues `2026-00N` after taking the talonario.

**Phase 4 — "Word y Excel": editor**
- 4.1 `.odoc` format + open/save commands + recent documents
- 4.2 TipTap base: bold, italic, underline, font family/size, alignment + justify, line spacing, lists, indent, Markdown input rules (`# `, `- `), undo/redo
- 4.3 ribbon (Inicio, Insertar, Diseño, Exportar) as tablist + toolbars with roving tabindex; insert image (alt text asked), table, link, code block
- 4.4 continuous page view (A4 width, page-break guides), editable header and footer, page settings
- 4.5 autosave 1.5 s after typing stops, visible "Guardado" status, automatic backups to a local folder (last 10 per document)
- 4.6 find and replace, word count · 4.7 spell-check: spellbook command, debounced decorations, keyboard-reachable suggestions, personal dictionary
- 4.8 open .docx (mammoth → DOMPurify → TipTap), .txt, .md (markdown-it)
- 4.9 export .docx / .dotx (headings, header/footer, PAGE and NUMPAGES fields, alt text) and HTML (`lang="es"`, standalone)
- 4.10 export PDF: TipTap JSON → Typst through the JSON input; tagged, title, language
- 4.11 "Trabajo de clase": Arial if installed else Liberation Sans, 12 pt, 1.5 spacing, justified, bold section headings, header with the configurable name, footer "página X de Y"
- 4.12 REVIEW-phase4 fixes: H1–H3 and M1–M7 before the phase closes. Decision: phones have no system picker for `.odoc`, so the editor lists every `*.odoc` in the output folder («Todos mis documentos») and hides «Guardar como…»; a failed save never closes the editor silently
- *Done when:* a class paper is written, spell-checked, reopened from recents and exported to .docx and PDF with correct page numbers; ribbon and editor work with the keyboard alone (Esc leaves the editing area).

**Phase 5 — Spreadsheet, AI, audit**
- 5.1 grid: `role="grid"`, arrow keys, Enter/F2 edit, formula bar · 5.2 HyperFormula `esES` (SUMA, PROMEDIO, + − × ÷), errors in plain Spanish
- 5.3 number and currency formats · 5.4 open/export .xlsx and CSV (function names mapped Spanish ↔ English; CSV `;` and UTF-8 BOM options)
- 5.5 AI settings: endpoint, model, own API key in `secrets`, off by default; consent screen naming the host, stored with date, revocable
- 5.6 "Corregir" and "Resumir" (Tab 2 text only): status "Enviando a <host>…", result shown as a preview to accept or discard
- 5.7 polish: empty states, error texts, phone performance
- 5.8 `release.yml` (deb, AppImage with its libraries' licences and sources (§0.12), NSIS, APK signed from secrets; fails unless the tag version is greater than the last release, so `versionCode` always grows; same identifier, so NSIS and .deb upgrade in place) [CI]; N → N+1 upgrade keeps data on Windows, Linux, Android [user]
- 5.8b full third-party licence and NOTICE texts for shipped code generated into `src-tauri/resources/licenses/` and bundled; "Acerca de" buttons «Ver licencia» / «Ver licencias de terceros» open them offline (REVIEW-phase0 M2; before any installer or APK is shared)
- 5.9 full WCAG 2.2 AA + compliance audit (done at REVIEW-phase5; COMPLIANCE.md has no `[ ]` left); ACCESIBILIDAD.md and PRIVACIDAD.md final; Orca / NVDA / TalkBack steps in PRUEBAS-DISPOSITIVO §9 [user]
- 5.14 REVIEW-phase5 fixes: H1 (AppImage licences and Ubuntu sources shipped, §0.12), M1 (spreadsheet undo + copies screen), M2 (unencrypted LAN AI said in the consent), M3 (release gated on tests); LOW when convenient
- 5.11 assisted template mapping (was 2.4): docx-preview render, select text → pick field → tag written into `document.xml` (merging split runs); table row → lines loop
- 5.12 `.opendocx.json` export/import for documents and templates (was 2.6)
- 5.13 PDF for imported templates (was 2.7): styled Typst layout by default (the UI says the exact layout is the Word file); optional exact conversion when `soffice` is installed (desktop)
- 5.10 README.md final, in Spanish: what it is, screenshots, build on Ubuntu / Windows / Android, release keystore (create once, back up, never lose), installing an update over the previous version, Verifactu notice, gestor questions
- *Done when:* every COMPLIANCE.md line is `[x]` or `[~]` with the gap written down; release artifacts build [CI]; nothing in the repo or app claims certification.

## 9. Compliance and accessibility summary (full checklist: `docs/COMPLIANCE.md`)

**Legal (safest design; the gestor confirms)**
- **RD 1619/2012:** number + series; issue date; operation date if different; issuer and recipient name, NIF, address; description, quantity, unit price; base; VAT rate and amount, or the configurable legend "Inversión del sujeto pasivo (art. 84.Uno.2.º f) Ley 37/1992)"; IRPF shown separately; total; 2 decimals. Correlative per series (§5), separate R series, correctives identify original + reason, issued invoices immutable (§7). Rates and legends are settings.
- **Verifactu (RD 1007/2023):** no claim, no submission, no chained hashes; the words "certificado", "homologado", "garantizado" never appear. Notice in Ajustes and README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar." Seam: `IssueHook`.
- **GDPR / LOPDGDD:** local data only; no telemetry, analytics or ads; network limited to LAN sync and opt-in AI with consent (no update checks); encrypted sync and backups with published libraries; PIN or device lock; export all data; client erasure keeping tax-required invoices; PRIVACIDAD.md + Ajustes screen (states plainly: DB not encrypted at rest, Drive folder syncs to Google, a lost phone cannot be wiped).
- **USA:** no data collection; WCAG 2.2 AA; published open-source crypto only.
- **Licences:** GPL-3.0-or-later; gate script + THIRD_PARTY_LICENSES.md; Arial never bundled (Liberation Sans fallback).
- **Questions for the gestor (README):** (1) whether storing invoice records makes opendocx a "sistema informático de facturación" under RD 1007/2023 once the obligation starts (currently scheduled for 2027 for the self-employed), and what to use then; (2) recovery series and per-device quote numbering; (3) IRPF rate and when ISP or 10 % VAT applies; (4) rectification by differences; (5) retention periods and what to do after them.

**Accessibility — WCAG 2.2 AA (checked every phase)**
| Criterion | How |
|---|---|
| 2.1.1, 2.1.2, 2.1.4 keyboard | Native controls first; ARIA patterns only for tabs, combobox, ribbon toolbar, grid; no single-key shortcuts; Esc leaves editor and grid |
| 2.4.3, 2.4.7, 2.4.11 focus | DOM order = visual order; 2 px focus ring token; sticky bars never cover the focused element; dialogs return focus |
| 1.3.1, 4.1.2, 3.3.2 semantics | Real headings, tables and `<label>`; hints and errors linked with `aria-describedby` |
| 4.1.3 status | One polite live region (Toaster): "Factura guardada", sync result; errors stay until dismissed |
| 1.4.3, 1.4.11, 1.4.1 colour | Tokens tested by `contrast.test.ts` in light and dark; paid/pending/overdue always text + icon |
| 1.4.4, 1.4.10, 1.4.12 text | rem units, reflow at 320 px and 200 %; Android system font size respected |
| 2.5.8, 2.5.7 pointer | Targets ≥ 24 px, 44 px in "Facturas"; nothing needs dragging |
| 3.3.1, 3.3.3, 3.3.7, 3.3.8 forms | Plain-language error next to the field with the fix; data never asked twice; PIN and passwords allow paste; QR has a paste alternative |
| 2.2.1, 2.3.1, 2.3.3 time and motion | Pairing code can be regenerated; auto-lock time adjustable; `prefers-reduced-motion`; no flashing |
| 3.1.1 + exports | `lang="es"` in app, HTML, PDF, .docx; tagged PDF with title; .docx headings and table header rows |
| Process | axe-core in component tests; manual keyboard pass each phase; Orca / NVDA / TalkBack notes [user]; ACCESIBILIDAD.md |

## 10. Build and test commands

**Linux (Ubuntu 24.04 dev; releases on ubuntu-22.04 so glibc 2.35 also runs on Debian 12)**
```
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
pnpm install
pnpm tauri dev                      # run the app
pnpm check && pnpm test             # svelte-check + vitest run
cargo test --workspace              # money, numbering, immutability, sync, backup
pnpm licenses:check                 # licence gate, rewrites THIRD_PARTY_LICENSES.md
pnpm build                          # frontend only (quick check)
pnpm tauri build --bundles deb,appimage   # AppImage licences/sources: release.yml (§0.12)
```
**Windows 10/11** [CI][user]: MSVC Build Tools ("Desktop development with C++"), Rust (rustup, msvc), Node 22, pnpm; WebView2 is preinstalled on 11 and installed by the NSIS bootstrapper on 10.
```
pnpm install
pnpm tauri build --bundles nsis     # src-tauri\target\release\bundle\nsis\opendocx_<version>_x64-setup.exe
```
Unsigned installer: SmartScreen → "Más información" → "Ejecutar de todos modos". First pairing triggers the Windows Firewall prompt: allow "Redes privadas" only.

**Android** [CI][user]: JDK 17+ (CI uses 21), Android SDK (compileSdk 37 + build-tools), NDK; set `ANDROID_HOME` and `NDK_HOME`. `src-tauri/gen/android` is committed: never run `tauri android init` (docs/ANDROID.md).
```
rustup target add aarch64-linux-android          # the APK is arm64 only (64-bit phones)
pnpm tauri android dev              # phone over USB
pnpm tauri android build --apk --target aarch64
scripts/check-apk.sh <apk> "$(node scripts/android-version.mjs)"   # id, versionCode, Auto Backup off, permissions
```
Sign every release with the same keystore: create it once (`keytool -genkeypair -v -keystore ~/opendocx-release.jks -alias opendocx -keyalg RSA -keysize 4096 -validity 10000`), back it up with its passwords outside the repo, point the git-ignored `keystore.properties` at it and run `scripts/sign-apk.sh`; CI reads the same keystore from secrets, only in a separate signing job on tags with a protected environment (REVIEW-phase3 M6). Update with `adb install -r` or by opening the APK: Android installs over the old version only if the key matches and `versionCode` is higher. Windows/Linux updates: run the new setup .exe / `sudo apt install ./opendocx_<version>_amd64.deb`. CI workflows are committed but stay unverified until the user pushes to GitHub.

## 11. Main risks and fallbacks
| Risk | Fallback |
|---|---|
| `typst-as-lib` lags behind Typst or bloats the APK | Implement Typst's `World` trait directly; measure APK size at 3.12 |
| `age` on Android / fixed work factor | Argon2id + XChaCha20-Poly1305 container (§6) |
| UDP broadcast blocked by the router | Address QR / paste; last known addresses |
| Click-to-map template UI (2.4) proves too hard | Ship 2.2–2.3 (pre-tagged .docx) and document the tags |
| TLS backend licence for the AI feature | Resolved: rustls + `ring` passes the gate; `ai` stays a feature so a build can drop it |
| Auto Backup flag cannot be set without editing `gen/android` | Done: `gen/android` committed with the marked edits; `check-apk.sh` re-checks every built APK |
| QR decoding in the web view too slow or camera blocked | Paste the pairing text (always offered) |
| Release keystore lost or another key used | Android refuses the update: sync to the PC or export a backup, uninstall, install, re-pair or restore; keep two copies of the keystore |
