# Review — Phase 0 (base structure)

Scope: the files listed by the main session (shell, config, CI, licence gate, docs stubs).
Already verified by the main session and not re-run here: `pnpm check`, `pnpm test` (42),
`pnpm build`, `cargo test --workspace`, `pnpm licenses:check` (109 npm / 405 crates), debug
Tauri build, keyboard walk, 200 % text at 360 px.

Result: **0 BLOCKER · 0 HIGH · 8 MEDIUM · 14 LOW.** Phase 0 can close once the MEDIUM items
are fixed or scheduled (M2 and M8 can wait for their deadline, stated below).

## BLOCKER

None.

## HIGH

None.

## MEDIUM

**M1 — Licence gate fails open outside Linux** · `scripts/licenses.mjs:128`
`import.meta.url === \`file://${process.argv[1]}\`` is false on Windows (`file:///C:/...`, back
slashes) and for paths with spaces or non-ASCII characters (percent-encoded), so
`pnpm licenses:check` exits 0 without checking anything. CI (Ubuntu) is not affected.
Fix:
```js
import { pathToFileURL } from "node:url";
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
```
(or move `isAllowed` to `scripts/spdx.mjs` and call `main()` unconditionally).

**M2 — Third-party notices and GPL legal notices are not shipped** · `scripts/licenses.mjs:81-113`,
`src/features/ajustes/Ajustes.svelte:35-43`
`THIRD_PARTY_LICENSES.md` lists only SPDX ids. MIT/BSD/ISC require the copyright and permission
notice, and Apache-2.0 requires the licence text plus NOTICE files, *with every binary*
(.deb, AppImage, NSIS, APK). "Acerca de" has no copyright line and no way to read the GPL.
Fix (deadline: before any installer or APK leaves the developer's machine): generate full
texts for shipped code (e.g. `cargo about generate` for crates; licence files of the runtime npm
deps `@tauri-apps/api` and `svelte`) into `src-tauri/resources/licenses/`, add them to
`bundle.resources`, and in "Acerca de" add «© 2026 autores de opendocx» plus buttons
«Ver licencia» / «Ver licencias de terceros» that open the bundled texts offline. Add a PLAN task.

**M3 — Privacy text contradicts itself or the plan** (GDPR art. 12 transparency)
- `docs/PRIVACIDAD.md:25` «No envía nada … ni a ningún tercero» contradicts :31-33 (opt-in AI
  sends text to an external service). → «…ni a ningún tercero, salvo al servicio de IA que tú
  actives y solo con tu permiso».
- `README.md:29` «sin nube» is too absolute (opt-in AI; a Drive folder the user picks).
  → «Sin cuentas, sin analíticas, sin publicidad y sin servidores de opendocx».
- `docs/PRIVACIDAD.md:12` must say that a folder synced by another service (Google Drive,
  OneDrive) copies the files to that service. PLAN §9 also requires two plain statements that are
  missing: the database is not encrypted on the device (protect it with the device lock), and
  opendocx cannot erase a lost phone remotely. Add a «Límites» section now (they are design
  decisions already taken).
- `src/lib/i18n/es.ts:45` «solo en este dispositivo» and «no se conecta a Internet» are true for
  this build; reword to «solo en tus dispositivos» and add the AI/sync exception in the same
  commit that adds LAN sync or AI.

**M4 — Accessibility statement claims features that do not exist yet** · `docs/ACCESIBILIDAD.md:9-25, :33`
«Qué hacemos» uses the present tense for field labels, «Factura guardada», pagada/pendiente,
error messages and PDF/.docx exports, none of which exist. Retitle to «Qué nos proponemos» or
append «(pendiente)» to each item not built. Row :33 «Ampliación al 200 % en pantalla de móvil»
was checked in headless Chromium only → «Hecha en Chromium a 360 px; pendiente en Android».

**M5 — Toasts: fixed timeout and possible obscuring** · `src/lib/ui/toast.svelte.ts:13,32`,
`src/lib/ui/Toaster.svelte:23-33`
Info messages vanish after 8 s with no way to pause (risk under 2.2.1 for a slow reader), and
stacked fixed toasts can cover a focused element at the bottom of the viewport (2.4.11); errors
never expire, so they pile up. Fix: keep the timer id per toast and pause it on
`pointerenter`/`focusin` of the toast (resume on leave); cap visible toasts at 3 (drop the oldest
non-error); add `html { scroll-padding-bottom: 8rem; }` in `theme.css` so focused elements scroll
clear of the toaster; let `Escape` on a focused toast close it.

**M6 — No automated axe check** · PLAN §9 «Process» row
Add `axe-core` (devDependency) and `src/app/App.test.ts`: render `App`, run axe with the
`color-contrast` rule disabled (jsdom cannot compute it; tokens are covered by
`contrast.test.ts`), expect zero violations for each of the three tabs. Add a
`toast.svelte.test.ts` with fake timers: info expires, error persists, `dismiss` removes.

**M7 — `.gitignore` gaps for secrets and real documents** · `.gitignore:19-29`
`git check-ignore` confirms these are **not** ignored: `.claude/settings.local.json` (local agent
permissions), `*.p12` / `*.pfx` (Windows code-signing certificates), signed `*.apk` / `*.aab`,
and real exports dropped at the repo root. Add after line 26:
```
.claude/settings.local.json
*.p12
*.pfx
*.apk
*.aab
/*.pdf
/*.docx
/*.dotx
/*.xlsx
```

**M8 — README lacks the questions for the gestor** · `README.md` (after :15) · PLAN §9
Add «Preguntas para tu gestor» with the five questions of PLAN §9 (RD 1007/2023 status once the
obligation starts for autónomos; recovery series and per-device quote numbering; IRPF rate and when
ISP or 10 % VAT applies; rectification by differences; retention periods). Deadline: before
phase 1 shows the first invoice.

## LOW

- **L1** `src/lib/ui/Toaster.svelte:9-19` — the polite live region contains the close button, so
  each message is read as «… Cerrar aviso». Put only the text in a visually hidden
  `<div role="status">` and render the visual list (with buttons) outside it.
- **L2** `src/lib/ui/theme.css:61-64` — `text-size-adjust: 100%` adds nothing with
  `width=device-width` and may stop Android WebView from applying the system font scale; the
  comment's claim is unverified. Remove both declarations and check on a device with the
  largest system font.
- **L3** `src-tauri/tauri.conf.json:8` vs `vite.config.ts:15` — `devUrl` uses `localhost`, Vite
  binds `127.0.0.1`; where `localhost` resolves to `::1` first, `tauri dev` waits forever. Set
  `"devUrl": "http://127.0.0.1:1420"`.
- **L4** `src-tauri/tauri.conf.json:23` — drop `asset: http://asset.localhost` (asset protocol not
  enabled); add `base-uri 'none'; form-action 'none'; object-src 'none'` (`base-uri` and
  `form-action` do not fall back to `default-src`).
- **L5** `src-tauri/capabilities/default.json:6` — `core:default` also grants tray, menu, image
  and window defaults the shell does not use; `app_info` needs no core permission. List only the
  sets used (e.g. `core:app:default`, `core:event:default`, `core:window:default`) and widen per
  feature.
- **L6** `src/lib/i18n/es.ts:40`, `crates/core/src/lib.rs:9-10`, `README.md:12` — the Verifactu
  notice exists three times with no cross-check, and the banned-word test (`lib.rs:40-46`) covers
  only the Rust constant. Add `src/lib/legal.test.ts`: notice verbatim in README and `es.ts`,
  equal to the constant parsed from `lib.rs`; no `/certificad|homologad|garantizad|verifactu/i`
  in `es.ts` values, README, `docs/PRIVACIDAD.md`, `docs/ACCESIBILIDAD.md` and the
  `tauri.conf.json` descriptions (only the notice key name may contain "verifactu").
- **L7** `src/lib/ui/contrast.test.ts:45-54` — add `["focus", "surface-2"]` (toast close button
  sits on `surface-2`). `theme.css:136` uses `filter: brightness(1.1)` for primary hover, which the
  test cannot see; replace with a `--primary-hover` token and test `on-primary` on it.
- **L8** `Cargo.toml:8` — `rust-version = "1.80"` is unverified against current Tauri 2 deps.
  Check with `cargo +1.80 check --workspace` or set the real MSRV.
- **L9** `src/lib/i18n/es.ts:14`, `README.md:7` — «Word y Excel» names Microsoft trademarks. Add
  «Word y Excel son marcas de Microsoft; opendocx no está afiliado a Microsoft» to README and
  «Acerca de».
- **L10** `docs/PRIVACIDAD.md:43-45` — retention years stated for every autónomo; the 6-year rule
  (Código de Comercio art. 30) applies to empresarios. → «4 años (Ley General Tributaria,
  art. 66) y 6 años si te aplica el Código de Comercio (art. 30); confírmalo con tu gestor».
- **L11** `README.md:9` — «Funciona en Android, Windows y Linux»: only Linux has been built.
  → «Está pensada para Android, Windows y Linux; hoy solo se ha probado en Linux».
- **L12** `src/lib/ui/theme.svelte.ts:28-31` — with no saved choice, a later OS theme change is not
  followed. Add a `matchMedia("(prefers-color-scheme: dark)")` `change` listener that applies only
  while `readSaved()` is `null`.
- **L13** `.github/workflows/ci.yml:15-29,38` — actions pinned by tag, not commit SHA; no
  `cargo fmt --check` / `cargo clippy --workspace -- -D warnings` step. Pin SHAs and add both.
- **L14** `package.json` — add `"packageManager": "pnpm@10.<x>.<y>"` and `"engines": { "node":
  ">=22" }` so local runs match CI; note in `scripts/licenses.mjs` header that
  `THIRD_PARTY_LICENSES.md` must be regenerated on Linux x64 (pnpm lists only the optional deps
  installed for the current platform, so a Windows run makes CI's `git diff` fail).

## Legal check

| Item | Result |
|---|---|
| RD 1619/2012 invoice fields | N/A — no invoice model yet (phase 1). |
| No "certificado / homologado / garantizado / Verifactu" claim | Pass. Scanned README, PRIVACIDAD, ACCESIBILIDAD, `es.ts`, `tauri.conf.json`, `package.json`, `src-tauri/Cargo.toml`, feature components. Only negations («No es una certificación», «sin garantía»). |
| Verifactu notice wording | Pass. Verbatim in `es.ts:40` (shown bold in `Ajustes.svelte:26`), `README.md:12`, `crates/core/src/lib.rs:9-10`. No AEAT submission, no hash chaining. Seam (`IssueHook`) not in code yet. Drift risk → L6. |
| Privacy claims true for this build | Pass for the app: CSP `connect-src 'self' ipc: http://ipc.localhost`, no HTTP client, no plugins, only the theme in WebView storage. Docs wording → M3. |
| GDPR | No personal data handled yet. PRIVACIDAD names the user as controller of client data (correct). Plan-required plain statements missing → M3. |
| Licences | `LICENSE` is the full GPLv3 text (35 149 bytes); `GPL-3.0-or-later` consistent in `package.json`, `Cargo.toml`, `tauri.conf.json`, `app_info`. SPDX parser fails closed on unknown/empty licences; allowlist is GPLv3-compatible (OFL only for fonts). Gaps → M1, M2. No fonts bundled (Arial not shipped). |
| `.gitignore` / private data | Data dirs, DB files, backups, `.env`, keys, keystores, `keystore.properties`, private templates/logos covered. 76 tracked files: no data, keys or real documents (fixtures `tests/fixtures/*.json` not reviewed here). Gaps → M7. |

## WCAG 2.2 AA check (shell)

| Criterion | Result |
|---|---|
| 2.1.1 / 2.1.2 Keyboard, no trap | Pass. Skip link → tabs (roving tabindex, arrows, Home/End, tested) → toggle → panel. |
| 2.1.4 Character shortcuts | Pass (none). |
| 2.4.1 Bypass blocks | Pass. Skip link to `main#contenido` (`tabindex="-1"`). |
| 2.4.2 Page titled | Pass (`opendocx`). |
| 2.4.3 Focus order | Pass. DOM order = visual order. |
| 2.4.7 Focus visible | Pass. 3 px `--focus` outline, offset 2 px, tested ≥ 3:1 on `bg`/`surface` (add `surface-2`, L7). |
| 2.4.11 Focus not obscured | Pass with risk: `main` keeps 6rem bottom padding; stacked toasts → M5. |
| 1.3.1 / 4.1.2 Semantics, name/role/value | Pass. `header`/`main`, h1 → h2 → h3, `dl` in Ajustes, tabs pattern, `aria-pressed` toggle, sr-only close label. No form fields yet. |
| 4.1.3 Status messages | Pass. Single polite `role="status"` region always in DOM; errors persist. Close-button text announced → L1. |
| 1.4.3 / 1.4.11 Contrast | Pass. 20 token pairs per theme (40 tests), light and dark; primary hover untested → L7. |
| 1.4.1 Use of colour | Pass. Selected tab = 4 px bar + bold + colour; toast kind = icon + text. |
| 1.4.4 / 1.4.10 / 1.4.12 Resize, reflow, spacing | Pass in Chromium at 360 px / 200 %; rem units; no fixed heights. Android font scale unverified → L2. |
| 2.5.8 Target size | Pass. `--target` 44 px for tabs, buttons, toast close; «Nueva factura» 64 px. |
| 2.5.3 Label in name | Pass. Toggle name «Tema oscuro» is in the visible label. |
| 2.2.1 Timing adjustable | Risk: 8 s info toasts → M5. |
| 2.3.1 / reduced motion | Pass. No animation; global `prefers-reduced-motion` rule. |
| 3.1.1 Language | Pass for the app (`<html lang="es">`); exports later (`DOCUMENT_LANG = "es-ES"` ready). |
| 3.3.x Forms and errors | N/A (no forms). |
| Process | axe missing → M6; Orca/NVDA/TalkBack pending [user]. |
