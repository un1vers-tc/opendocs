# Review — Phase 3 (phone and sync)

Scope: `git diff 042cc78..fdfbc6c`: `crates/sync/src/*`, `crates/sync/tests/backup.rs`, `src-tauri/src/{sync,backup,lib}.rs`,
`src-tauri/gen/android` (manifest, backup rules, build.gradle.kts, MainActivity), `scripts/{sign-apk,check-apk}.sh`,
`.github/workflows/android.yml`, `docs/ANDROID.md`, README (keystore), `src/features/sync/*`,
`src/features/ajustes/BackupSettings.svelte`, `src/lib/ui/{theme.css,Table.svelte}`, `src/lib/i18n/es.ts` (sync, backup).
Phase 2 LOW fixes in the range read lightly (one conflict found: M2). Tests not re-run here; Gradle build, camera, signing
and devices unverified [CI][user].

Result: **0 BLOCKER · 1 HIGH · 7 MEDIUM · 16 LOW.** Fix H1 and M1–M4 before Phase 3 closes; M5–M7 before an APK is shared.

## Decisions checked

- **QR with jsQR in the web view instead of `tauri-plugin-barcode-scanner`: confirmed.** The plugin's Android part ships
  Google ML Kit / Play services code under Google's terms (not GPL-compatible to redistribute) and ML Kit reports usage to
  Google (no-telemetry rule). jsQR is Apache-2.0, offline, lazy-loaded; frames never leave the web view; paste stays the
  alternative (WCAG 3.3.8). jsQR is unmaintained since 2020: acceptable for a pure decoder, keep it lazy-loaded.
- **«No he emitido ninguna factura después de esta copia»: not needed, dropped from PLAN §5.** The app cannot check the
  claim; old copies are common (30-day reminder), and one wrong tick creates two different invoices with the same number,
  the one thing the design guarantees never happens. A restored device issues only after a transfer from the live holder
  or a forced recovery (new series, legal under art. 6.1.a RD 1619/2012; gestor question 2). The year-change return to the
  plain series stays planned (L13).
- **Restore gives a new device id and tag: correct** (the old key and PSKs are not in the copy, so a copy cannot clone a
  device). Two real problems follow: H1 (tag from an old device list) and M4 (peers and the home screen keep the old identity).
- **Crypto:** only `snow` (Noise XXpsk3 / KKpsk2, 25519, ChaChaPoly, BLAKE2s), HKDF-SHA256 (RustCrypto) and `age`
  (scrypt 2^16 + ChaCha20-Poly1305). Framing, chunking and the HKDF composition are glue, not new primitives. ✔
- **LAN attacker:** cannot pair without the QR token (256 bit, 5 min, single use, user approval, client pins the PC key
  before proving the token), cannot open a session without static key + PSK, and the prelude is bound as prologue. Can see
  device ids (UDP probe, clear prelude), learn that opendocx runs, and delay sync (hold the single session 10 s, trigger the
  60 s pause, spoof a discovery answer: L1). Accepted for a home LAN.
- **Stolen backup:** all synced data (clients, IBAN, invoices), no keys or pairings; protected only by the password (M5).
  **Stolen device / app-data folder:** DB and `secrets` are plaintext, so it can impersonate the device on the home LAN
  until «Desvincular» (documented in PRIVACIDAD).

## BLOCKER

None.

## HIGH

**H1 — A restored device takes its series tag from the copy's old device list: two recoveries can open the same invoice
series** · `crates/sync/src/backup.rs:595-619`, `crates/core/src/settings.rs:291-310`, `crates/sync/src/lease.rs:101-108`,
`crates/sync/src/pairing.rs:506-525`
`restore` calls `register_device` on the registry inside the copy. Devices paired after the copy are missing, so the
restored device can get a tag a live device already has. Example: copy made on the PC (registry `{PC:""}`), later the
phone is paired (tag `B`), the PC holding the talonario dies, the copy is restored (new PC gets `B`). The phone cannot
reach the new identity, so the user taps «Recuperar» on the phone on site and again on the PC at home: both compute
letter `B` + tag `B` at the same epoch → both issue `BB-2026-001`. Rule broken: numbers never duplicated across devices.
A restored PC, acting as pairing server, also hands out tags from the same old list to new devices. The same window
duplicates `PB-…`/`AB-…` quotes and delivery notes (non-fiscal).
Fix: in `restore`, before registering itself, reserve the next 8 free tags in `device_registry` under placeholder ids
(`reserved:<n>`, name "") for devices paired after the copy, then register the restored device (it gets the 9th; tags
are never reused, so the server never hands the reserved ones out). In `pairing::accept`, a client whose tag sits in a
`reserved:*` entry keeps it (replace the placeholder). Restore text (M4) says «vuelve a vincular antes de recuperar».
Test in `crates/sync/tests/backup.rs`: copy → pair phone (B) → issue → restore on a new DB → `recover` on both → the two
suffixes differ; re-pair → the phone keeps `B`.

## MEDIUM

**M1 — «Restaurar» brings back clients erased after the copy (GDPR art. 17)** · `crates/sync/src/backup.rs:581-651`
The live DB is replaced by the copy. A client erased since then comes back with name, NIF and address. If no other device
holds the erasure, the data stays. «Fusionar» keeps erasures (`backup.rs:990-1012`); «Restaurar» does not.
Fix: in the `with_attached` block (`backup.rs:630-640`), for every `main.clients WHERE erased_at IS NOT NULL` (and every
`audit_log` `erase_client` id) run `privacy::ANONYMISE_CLIENT` on `incoming.clients` and clear the client snapshot of
`incoming` documents that may still change (M2 predicate). Then the restore texts can say erasures are kept. Test: copy →
erase client → restore → client anonymised.

**M2 — Sync and «Fusionar» scrub pending rectificativas, undoing REVIEW-phase2 L12** · `crates/sync/src/merge.rs:259-277,340-357`,
`crates/sync/src/backup.rs:1015-1033` vs `crates/core/src/privacy.rs:66-69`
Local erasure keeps the client data in a pending rectificativa draft (RD 1619/2012 art. 15). The peer applying the erasure
clears it. Its newer HLC then wins back on the origin, so the rectificativa cannot be issued anywhere.
Fix: export one predicate from core (`privacy::SCRUBBABLE_DOCS` = not issued fiscal AND NOT a live rectificativa draft) and
use it in `erase_client`, `scrub_documents`, `scrub_if_client_erased` and `clear_erased_snapshots`. Test: PC erases a client
with a pending R draft → sync both ways → the draft still has the client on both devices and issues.

**M3 — Conflicts found by «Fusionar» neither block issuing nor have a message** · `crates/sync/src/backup.rs:1076,1125-1127`,
`crates/core/src/documents.rs:605`, `src/lib/i18n/es.ts:538-550`
Backup merge quarantines with `issued_document_differs` / `document_number_conflict`. `BLOCKING_SYNC_REASONS` only knows
`content_hash_mismatch` / `number_collision`, so an invoice number clash from a copy does not block issuing (PLAN §6). The
alert shows the generic «Llegó un dato…». `is_constraint` also labels trigger aborts as a number conflict.
Fix: use the sync reasons: `content_hash_mismatch`; for UNIQUE errors (extended code, as `merge.rs:97-108`)
`number_collision` for issued facturas/rectificativas, else `duplicate_number`; other refusals `rejected`. Add one merge test
that `issue` then returns `sync_conflict_unread`.

**M4 — After a restore, peers and the home screen keep pointing at the old identity** · `src-tauri/src/sync.rs:1422-1454`,
`src/features/sync/TalonarioLine.svelte:62-74`, `src/features/sync/SyncSettings.svelte:308-317`, `src/lib/i18n/es.ts:727-728`
The restored PC has no pairings. The phone keeps the old PC entry (old key) and fails every 5 min. The holder is usually the
old id, so the home screen of «PC de casa (restaurado)» says «El talonario lo tiene «PC de casa»» and offers «Traer el
talonario», which can only fail (`holder_not_linked`). The post-restore text says to use «Sincronizar», which cannot work
before re-pairing.
Fix: (a) store `replaces: [previous_device, manifest.device_id]` in the restored device's `device_registry` entry (it syncs).
A peer that learns it marks that old peer «Sustituido por «…»», stops auto-sync to it and offers «Desvincular».
(b) When `holder_linked` is false, hide «Traer» and say «Ese dispositivo ya no está vinculado: vuelve a vincularlo, o
recupera el talonario si ya no existe». (c) New `backup.talonario` text: «Vuelve a vincular el móvil (Ajustes → Sincronizar
con el móvil). Si el talonario estaba en este dispositivo y no lo tiene otro, usa «Recuperar el talonario»: las facturas
nuevas seguirán una serie nueva.»

**M5 — Weak copy passwords: a stolen copy (often in Google Drive) is guessed offline** · `src/features/ajustes/BackupSettings.svelte:87-96`,
`crates/sync/src/backup.rs:258-260`, `src/lib/i18n/es.ts:692-693`
Only length ≥ 10 is checked, at scrypt 2^16. Some users will type the example «tejado azul limón» itself. Others pick
`1234567890` or their NIF. GDPR art. 32: the password is the only protection of a file that leaves the device.
Fix: in Rust (`export`) and in the form, refuse the example phrase, one repeated or sequential character run, the issuer's
NIF/name/phone, and a short built-in list of common passwords (e.g. the 200 most common, about 2 KB). Inline error:
«Esa contraseña es fácil de adivinar. Usa tres palabras tuyas que no estén en el ejemplo.» Optional: «Proponer una
contraseña» (4 random words from a bundled Spanish list, ≥ 44 bit).

**M6 — The release key is exposed to every PR build and to all build-time code** · `.github/workflows/android.yml:14-19,64-91`,
`scripts/sign-apk.sh:69-79`
Signing runs on `pull_request` (same-repo branches get secrets) in the same job as `pnpm install`, cargo build scripts and
Gradle plugins. Any of these can change PATH tools (`apksigner` is looked up in PATH first) or the scripts before the
signing step runs. The output is a release-signed APK of unreviewed code. It installs over the real app.
Fix: job `build` (no secrets) uploads the unsigned APK. Job `sign` runs with `needs: build`, only on `v*` tags or
`workflow_dispatch` from main, and uses `environment: android-release` with a required reviewer. It only downloads the
artifact and calls absolute `$ANDROID_HOME/build-tools/<pinned>/{zipalign,apksigner}` (add `OPENDOCX_BUILD_TOOLS` to
`sign-apk.sh`, skip the PATH lookup when set). Pin all actions by SHA (REVIEW-phase2 L13). Fix the README «GitHub Actions»
paragraph to match.

**M7 — Edge-to-edge without insets: system bars and the keyboard can cover the tabs, buttons and the focused field**
[user] · `src-tauri/gen/android/app/src/main/java/es/opendocx/app/MainActivity.kt:8`, `index.html:5`
`enableEdgeToEdge()` (and targetSdk 36 on Android 15+) draws the web view under the status and navigation bars. No inset is
applied in Kotlin or CSS. This breaks WCAG 2.4.11 (focus not obscured) and the 44 px targets at the screen edges.
Fix (marked `opendocx:`): in `MainActivity.onCreate`, `ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content))`
pads by `systemBars() or displayCutout() or ime()` and returns `CONSUMED`. Also add `viewport-fit=cover` with
`padding: env(safe-area-inset-*)` as a fallback. Add two checks to `docs/PRUEBAS-DISPOSITIVO.md`: tabs not under the status
bar; the keyboard never covers the field being typed in.

## LOW

- **L1** Discovery: the first «here» answer wins and `connect_any` stops at the first TCP connect, so a spoofed answer
  blocks sync (`src-tauri/src/sync.rs:1278-1280,851-859,1314-1318`). On `handshake_failed` try the remembered addresses
  too. The LAN delay via the throttle (`crates/sync/src/server.rs:90-100`) is accepted; note it in PRIVACIDAD.
- **L2** `scripts/check-apk.sh:36-38`: also fail if the manifest has `debuggable=true` (a debuggable APK lets `adb run-as`
  read the plaintext DB and keys), and print `targetSdkVersion`.
- **L3** The APK is arm64 only (`android.yml:50,65`, README): say «solo móviles de 64 bits» in README/ANDROID.md, or add
  `armv7-linux-androideabi` if the user's phone needs it.
- **L4** Alert texts (`es.ts:536,543-544`, `src-tauri/src/sync.rs:1594-1598`, `TalonarioLine.svelte:57`): «no se puede
  emitir» shows for every alert, but only `number_collision`/`content_hash_mismatch` block. `duplicate_number` says
  «factura» but means presupuesto/albarán. Alerts do not say which document. Count only blocking alerts for that line,
  and add `display_number` (from `row_json`) to `SyncAlert` so the user can tell the gestor which number.
- **L5** Typed confirmations differ: RESTAURAR is case-sensitive (`BackupSettings.svelte:157`); RECUPERAR is not, yet
  its error says «en mayúsculas» (`es.ts:570`, `SyncSettings.svelte:224`). Make both case-insensitive. Text: «Escribe la
  palabra RESTAURAR».
- **L6** Empty password on «Comprobar» shows «al menos 10 letras» (`BackupSettings.svelte:123-126`): use «Escribe la
  contraseña de la copia».
- **L7** «Fusionar… No borra nada» (`es.ts:715`) is not true: newer deletions and erasures in the copy apply. Text: «Añade
  lo que falta y trae los cambios más recientes de la copia.»
- **L8** The recovery dialog does not show the new series (`es.ts:567-568`). Add `sync_recovery_preview` (suffix as
  `recover` would compute it) and show «Las facturas nuevas serán B-2026-001, B-2026-002…; las ya emitidas no cambian.
  Coméntalo con tu gestor.»
- **L9** `PairDialog.svelte:125-149`: the whole dialog body (QR, steps, textarea, nested `role="alert"`) is one
  `aria-live` region, so updates are read twice or at length. Keep one polite status line for the phase.
- **L10** Leftovers: a crash leaves `.opendocx-backup-*` work dirs with a plaintext DB copy (`crates/sync/src/backup.rs:221-240`).
  The phone keeps `copia-elegida.opendocx-backup` in its cache (`src-tauri/src/backup.rs:228-231`). Remove stale work dirs at
  start-up and on client erasure; delete the cache copy after restore or merge.
- **L11** `unpack` reads each ZIP entry into memory up to 256 MiB (`crates/sync/src/backup.rs:438-447`): stream the
  database entry to disk under the same limit (phones with 2–3 GB RAM).
- **L12** Pairing approval shows only the name the phone chose (`crates/sync/src/pairing.rs:495`, `PairDialog.svelte:128-132`).
  A photographed QR works for 5 minutes. Optional: a 4-digit check from `HKDF(handshake_hash, "check-v1")` on both screens.
- **L13** Return to the plain series at a year change (PLAN §5) is not built. Plan it for Phase 5, with a typed confirmation
  that the old holder is gone and unlinked.
- **L14** Without the talonario the form only offers «Lista para emitir» (`DocumentForm.svelte:617-624`). PLAN 3.10 wants
  one confirmation that syncs, transfers and issues: at least put the «Traer el talonario» button next to the hint.
- **L15** `docs/PRIVACIDAD.md:44` still says «(cuando esté disponible)». Add three points: the PC opens port 47615 on the
  local network while a device is linked; device keys are stored like the database; a forgotten copy password means the
  copy is lost.
- **L16** Reflow was checked at 360 px. WCAG 1.4.10 asks for 320 CSS px: re-check Table cards, Dialogs and the QR
  dialog at 320 px and 200 % text.

## Legal checks (docs/COMPLIANCE.md)

| Area | Result |
|---|---|
| RD 1619/2012 numbering | Single talonario, commit-then-send transfer, max-merged counters, `UNIQUE`, recovery series, immutability triggers also on synced rows, issuing blocked by unread conflicts ✔ (loopback tests). Gap: H1, M3 |
| Rectificativas | R series under the talonario ✔; pending drafts lose client data through sync (M2) |
| Verifactu | No «certificado/homologado/garantizado/Verifactu» in the diff (re-scanned) ✔; nothing sent to AEAT ✔ |
| GDPR | Data on device; sockets only in Rust, private ranges only; listener only while unlocked and linked ✔; sync and copies encrypted with published libraries ✔; Auto Backup and device transfer off [CI][user]; camera frames stay in the web view ✔. Gaps: M1, M2, M5, L10, L15 |
| Licences | jsqr Apache-2.0, snow, age, scrypt, hkdf, qrcode, zip in THIRD_PARTY_LICENSES ✔; no ML Kit ✔; Gradle libraries inside the APK still outside the gate (known, ANDROID.md) |
| Release key | Keystore, `keystore.properties`, `*.idsig` ignored, none tracked ✔; same-key check with `certSha256` ✔; CI hygiene M6 |

## WCAG 2.2 AA (sync, pairing, QR, backup, phone layout)

| Criterion | Result |
|---|---|
| 2.1.1 Keyboard | Native buttons/fields everywhere; scanner has «Dejar de escanear»; paste path for the QR ✔ |
| 2.4.3 / 2.4.7 Focus | `focusLater` on every step (password, summary, question, submit) ✔ |
| 2.4.11 Focus not obscured | No sticky bar ✔; Android insets M7 [user] |
| 1.3.1 / 4.1.2 Labels, structure | Fields labelled, QR `alt`, textarea label; table cards keep explicit roles and visually hidden headers ✔; unlink button name starts with its visible text (2.5.3) ✔ |
| 4.1.3 Status | `announce()` for results, pairing, copy, restore ✔; double reading in PairDialog L9 |
| 1.4.3 / 1.4.11 Contrast | Theme tokens only; QR on white with quiet zone in dark mode ✔ |
| 1.4.1 Colour | Warnings carry text + icon ✔ |
| 1.4.4 / 1.4.10 Text, reflow | rem units, cards at ≤ 36 rem ✔; 320 px check L16; Android font size [user] |
| 2.5.8 Targets | Buttons and 44 px check rows ✔ |
| 3.3.1 / 3.3.3 Errors | Inline, plain Spanish with the fix ✔; L5, L6 wording |
| 3.3.8 Accessible authentication | Paste allowed, show-password toggle on making a copy ✔ (not on «Comprobar»: add it) |
| 2.2.1 Timing | Pairing code regenerable; approval wait ~110 s then «Generar otro código» ✔ |
| 2.3.3 Motion | No new animation; camera only on request ✔ |
