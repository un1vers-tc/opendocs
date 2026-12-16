# Review — Phase 5 (spreadsheet, .xlsx/CSV, optional AI, release, licences, templates) + 5.9 audit

Scope: `git diff 038d496..d226d43` (Phase 5 tasks and the REVIEW-phase4 fixes merged in that range).
Line numbers are those of d226d43. The 5.9 audit covers the whole app (`docs/COMPLIANCE.md`).

Totals: BLOCKER 0 · HIGH 1 · MEDIUM 3 · LOW 9

## BLOCKER
None.

## HIGH

**H1 — The AppImage ships LGPL system libraries without their licence texts or a source offer.**
`.github/workflows/release.yml:90-91, 97, 175, 186` · `README.md:69, 164`.
linuxdeploy copies GTK 3, WebKitGTK, libsoup, GLib and other LGPL/GPL libraries into the AppImage.
Distributing their binaries requires their licence texts and the corresponding source, or a written
offer (LGPL-2.1 §6, GPL-3.0 §6). `THIRD_PARTY_NOTICES.txt` has neither. The .deb, NSIS and APK use
the system's WebView and bundle none of these libraries.
Decision (DOUBT 1, PLAN §0.12): **drop the AppImage**. The .deb already covers both Linux targets
(Ubuntu 22.04/24.04 LTS, Debian 12 Xfce), installs over the previous version through apt, and
creates no redistribution duty. Fix:
- `release.yml:91`: `pnpm tauri build --bundles deb --ci`. Delete line 97. At `:175` change the
  check to `-eq 3` with the comment `.deb, setup .exe, .apk`. Delete the AppImage line from the
  notes (`:186`). Update the header comment (`:9`).
- `README.md:69, 164`: refer to the `.deb` only.
- CLAUDE.md «Targets» still says `.deb/AppImage`. Only the user edits that file: tell them.

## MEDIUM

**M1 — Spreadsheet: one key can erase a whole range, and nothing brings it back.**
`src/features/hoja/SheetScreen.svelte:466-475` (`clearSelection`), `:486-487`. Supr/Retroceso
clears every selected cell at once. There is no undo (Ctrl+Z does nothing). Autosave writes the
result within seconds. Automatic copies of the `.ohoja` file exist (`odoc.rs:31`), but no screen
offers them. Fix:
- Add an undo/redo stack over `write()` batches, with at least 50 steps: Ctrl+Z, Ctrl+Y and a
  «Deshacer» button in the tools (for touch).
- Announce «Borradas N celdas. Ctrl+Z para deshacer».
- Reuse `BackupsDialog` for `.ohoja` files («Copias automáticas»).

**M2 — AI over `http://` on the local network: the consent does not say that text and key travel
unencrypted.** `crates/core/src/ai.rs:157-160` · `src-tauri/src/ai.rs:147` ·
`src/features/ajustes/AiSettings.svelte:161-182` · `src/lib/i18n/es.ts:1102-1113`.
For `http://192.168.x.x` or `http://10.x.x.x` (shared school or office Wi-Fi), anyone on that
network can read the text and the `Bearer` key. Informed consent (GDPR art. 7, and art. 32 for any
personal data in the text) needs this said. Fix:
- Add `secure: bool` (scheme is https) to `AiStatus`.
- When it is false, add a line to the consent dialog and to the status text: «La conexión con
  {host} no va cifrada: otra persona de tu red podría leer el texto y la clave. Úsalo solo en tu
  propia red.»
- Loopback (`localhost`, `127.0.0.1`, `::1`) can skip the warning.

**M3 — A release does not prove that the tests pass.** `.github/workflows/release.yml:36-62`.
The `check` job only verifies versions, and the `linux` job only runs the licence gate. A tag on a
commit whose CI failed (numbering, money or immutability tests) still builds the installers. Fix:
add a `test` job (`pnpm check`, `pnpm test`, `cargo test --workspace`) to `needs:` of `linux`,
`windows` and `android`. As an alternative, fail `check` unless
`gh run list --commit "$GITHUB_SHA" --workflow ci.yml --json conclusion` reports `success`.

## LOW

- **L1** `src-tauri/src/portable.rs:110-111`: the exact PDF uses `std::fs::write`, which replaces an
  existing file of the same name. The module promises the opposite (`:3`). Use `write_new` and
  return the free name it picks.
- **L2** `crates/export/src/office.rs:190-197`: on Windows, `child.kill()` stops `soffice.exe` but
  not its `soffice.bin` child. The child holds the work folder, and `WorkDir::drop` fails silently,
  so a filled invoice stays in the app cache. On timeout run `taskkill /T /F /PID`. At start-up,
  delete any `app_cache_dir()/exact-pdf-*` folders.
- **L3** `crates/export/src/office.rs:23-28`: the fresh LibreOffice profile does not turn off its
  update check. Add `/org.openoffice.Office.Jobs/Jobs/org.openoffice.Office.Jobs:Job['UpdateCheck']/Arguments`
  `AutoCheckEnabled=false`. This guarantees that the conversion never starts a network request.
- **L4** `crates/export/src/office.rs:242-244`: a PDF with object streams skips the tagged, language,
  title and Arial checks. Either refuse it (and record which LibreOffice version produced it), or
  inflate the streams before checking.
- **L5** `crates/core/src/portable.rs:288`: an imported draft keeps the file's IRPF rate even when
  Ajustes does not offer it, and any value up to `u32` is accepted. Use the rate when it is in
  `settings::tax().irpf_options_bp`, otherwise `irpf_default_bp`, and report the change.
- **L6** `crates/core/src/ai.rs:188`: `*.localhost` names count as local (http allowed, no proxy)
  whatever DNS returns for them. Accept only `localhost`, or resolve the name and require loopback.
- **L7** `src/features/hoja/SheetScreen.svelte:1209-1211`: cells inside a selection differ from the
  others only by a light background (`--surface-2` on `--bg`, below 3:1; WCAG 1.4.11). The inverted
  and underlined headers mitigate this. Add `box-shadow: inset 0 0 0 2px var(--primary)` to
  `td.picked`.
- **L8** `SheetScreen.svelte:765, 949` and the Toaster: three polite live regions can speak the same
  change twice. Check this with Orca and NVDA (PRUEBAS-DISPOSITIVO §9). Merge `spoken` into `live`
  if it does.
- **L9** `scripts/licenses.mjs:28-35`: `SHIPPED_TARGETS` and `BUILT_TARGETS` are hand-written. Add a
  Vitest that reads every `--target` and `rustup target add` in `.github/workflows/*.yml` and fails
  if one is missing (this is the condition attached to DOUBT 2).

## DOUBT decisions (recorded in PLAN §0.12)
1. **AppImage:** dropped (H1). Linux ships the .deb only.
2. **Licence gate skips crates never built for opendocx targets:** accepted. The skip list comes
   from `cargo metadata --filter-platform` for every built target, not from a hand list, and the
   script prints it on every run. Code that is never compiled is never distributed, so it creates
   no licence duty. Condition: L9. Today the only crate skipped is `webpki-root-certs`
   (CDLA-Permissive-2.0, WebAssembly only).
3. **.xlsx import with PizZip in the web view instead of calamine/csv:** accepted. PizZip is already
   a dependency (MIT OR GPL-3.0). The import uses the same `zipTooBig` limits as .docx, refuses
   DTDs, never reads macros, and imports formulas that point to other files or sheets as values.
   Number formats need `styles.xml`, which calamine does not expose. PLAN §2 is updated.
4. **AI on Android reads the system CA folders:** accepted for now. It fails closed: no roots means
   no connection. Limits: the app cannot see CAs the user installed or disabled, so a school proxy
   that inspects TLS gives «no se pudo conectar». This is checked on a real phone [user]
   (PRUEBAS-DISPOSITIVO §9). Revisit if `rustls-platform-verifier` (Android init) becomes
   acceptable.

## Legal
| Check | Result |
|---|---|
| RD 1619/2012 | The `.opendocx.json` import never overwrites and never renumbers. Issued documents become numberless drafts, and the `content_hash` and totals are re-checked (`portable.rs:138-199`). An imported corrective needs its original here. Templates: `missingFor` requires every art. 6 field, and `texto_legal` carries «Rectifica la factura … Motivo …» (`documents.rs:512`). The exact PDF is offered only when the template has no gaps (`DocumentView.svelte:357`). ✔ |
| Verifactu | Re-scanned the whole repo: «certificado/homologado/garantizado» appears only in rule documents, the guard tests (`legal.test.ts`, `core/src/lib.rs:63`) and the spelling dictionary. The notice is in Ajustes (`Ajustes.svelte:41`), `README.md:12`, `PLANTILLAS.md:9` and the release notes. Nothing is sent to the AEAT. ✔ |
| GDPR | AI is off by default. Consent is per host, stored with its date and revocable, and revoking deletes the key from the WAL and the pre-migration copies. The key lives in `secrets`, never synced, exported or backed up (`backup.rs:55-63`). Redirects are not followed, and the web view CSP is unchanged. M2 is open. Erased clients are never revived by an import (`portable.rs:301-315`). ✔ |
| Licences | HyperFormula is GPL-3.0-only (bundle documented). `ring` and `rustls` are allowed. docx-preview is Apache-2.0. The full texts are bundled in the web assets (all platforms), and the REVIEW-phase0 M1 Windows path bug is fixed (`licenses.mjs:386`). H1 is open. |

## WCAG 2.2 AA (Phase 5 screens)
| Item | Result |
|---|---|
| Keyboard | Grid: one Tab stop, arrows/Home/End/PgUp/PgDn, Enter/F2, Esc, no trap. AI and consent dialogs. Mapper: lists instead of mouse selection. Licence `<details>`. ✔ |
| Focus | 4 px ring on the active cell. `scroll-margin` keeps it clear of the sticky headers. The AI result gets focus. ✔ |
| Labels | Fields through `Field`. The edited cell is labelled «Editando B3». CSV choices use `fieldset`/`legend`. ✔ |
| Contrast / colour | Tokens are tested. Errors show ⚠ + text. Pressed tools have a border and bold text. L7. |
| Targets | Tools 36 px, licence summaries 44 px. ✔ |
| Motion | No new animation. ✔ |
| Errors | AI codes become Spanish sentences. «Celda» shows an inline error. Formula errors are explained in words. ✔ |
| Screen readers | Not yet run [user]: PRUEBAS-DISPOSITIVO §9. |
