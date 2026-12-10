# opendocx — working rules (summary of docs/SPEC.md; architecture in docs/PLAN.md)

**Goal.** Open-source Tauri v2 app (GPL-3.0-or-later), UI 100 % in Spanish (Spain):
1. "Facturas y albaranes": invoice / quote / delivery-note / corrective-invoice templates for a self-employed drywall contractor (non-technical user: big buttons, large text, "➕ Nueva factura" first).
2. "Word y Excel": document editor + simple spreadsheet for an ASIR student.
Targets: Android APK, Windows .exe (NSIS), Linux .deb/AppImage (Ubuntu LTS, Debian 12 Xfce).

**Stack.** Svelte 5 (runes) + Vite + TypeScript strict · Rust workspace: `crates/core` (model, money in integer cents, numbering, SQLite via rusqlite, immutability), `crates/sync` (Noise over TCP, backup), `crates/export` (Typst PDF, xlsx) · `src-tauri` thin command layer · pnpm.

## Token-saving rules (MANDATORY)
- Chat only when strictly necessary. One line per finished phase: `✔ Fase N terminada — <qué funciona> — siguiente: <qué sigue>`. Blocked: `✖ <problema> — necesito: <qué>`. Status lines in Spanish. No explanations, summaries or snippets in chat.
- Never re-read files already in context; read with offset/limit.
- Subagents answer in ≤ 10 lines or write a report file and return its path.
- Check before installing. Full builds only at the end of a phase.
- Few, useful tests: invoice calculations, numbering, .docx export, sync.

## Progress rules (MANDATORY)
- Small tasks. After EVERY task: update `docs/PROGRESO.md` (≤ 40 lines: phase, done, in progress, exact next step, decisions, open problems, `Fable calls: N/5`) and commit (`feat:`, `fix:`, `docs:`…).
- Never more than a few minutes without a commit. If context fills up: update PROGRESO.md + commit first.
- Resume command: `Read CLAUDE.md and docs/PROGRESO.md and continue`.

## Subagents (`.claude/agents/`)
- `architect` (opus): writes/updates `docs/PLAN.md`; at the end of each phase reviews that phase's diff → `docs/REVIEW-phaseN.md` (severity-ordered, legal + WCAG), ≤ 5 lines back. Give it only the needed files.
- `fable-advisor` (fable, effort high): last resort ONLY — when a report has a `DOUBT:` line about an expensive architecture/data-model decision, sync/backup security, unclear legal/accessibility point, or a bug the expert failed twice. Never for planning or routine work. One precise question + minimal excerpts → `docs/FABLE-N.md`, ≤ 5 lines back. Max 1 per phase, 5 total (1 already used for the plan); check/update the counter in PROGRESO.md. If limit reached or no credits: architect decides, note it in PROGRESO.md, do not retry.
- `expert` (opus): docx/dotx import-export, sync + encryption, Tauri Android/Windows setup, xlsx export, bugs not fixed after 2 attempts.
- Roles are those of docs/SPEC.md §2 (keep Fable usage low). Main session (`/model sonnet`) does everything else (screens, forms, styles, simple tests, docs).

## Compliance rules (full list: docs/COMPLIANCE.md, verified by architect each phase)
- RD 1619/2012: all mandatory invoice fields; correlative numbering per series; `2026-001`, corrective `R-2026-001` referencing original + reason; issued invoices never deleted/edited (only rectified or archived); numbers never duplicated across devices (lease design, PLAN §5).
- Verifactu: NOT certified software. Never say "certificado/homologado/garantizado". Nothing is sent to AEAT. Notice in Ajustes + README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar."
- IVA 21 % default / 10 % / inversión del sujeto pasivo (legal wording) per invoice; IRPF 0/1/7/15 % configurable; always 2 decimals.
- GDPR: data only on device (OS app-data dir); no telemetry/analytics/ads; network only for LAN sync and opt-in AI (explicit consent); encrypted backups + sync (standard libraries only, no custom crypto); PIN lock; export all data; erase client data keeping tax-required invoices.
- Licences: every dependency GPL-3.0-compatible; `THIRD_PARTY_LICENSES.md`; licence check fails on unknown licences; never bundle Arial (Liberation Sans fallback).
- WCAG 2.2 AA: keyboard-only, visible focus, labels, aria-live announcements, contrast 4.5:1 / 3:1 in light+dark, never colour alone, 200 % text, targets ≥ 24 px (44 px in Facturas), plain-language inline errors, reduced motion, tagged PDF, real headings/table headers in .docx.
- Releases install over the previous version: APK always signed with the same user-owned keystore (never committed), increasing `versionCode`, fixed identifier `es.opendocx.app`. No network auto-update.
- NEVER commit invoices, clients, contractor details, IBAN, logos, backups, API keys. Test data is invented.

## Folders
`src/` (app/, lib/ui, lib/api, lib/i18n/es.ts, features/{facturas,editor,hoja,sync,ajustes}) · `src-tauri/` · `crates/{core,sync,export}` · `tests/fixtures/` · `docs/` · `scripts/` · `.github/workflows/`

## Commands
```
pnpm install            # once
pnpm tauri dev          # run the app (Linux needs libwebkit2gtk-4.1-dev, see README)
pnpm test               # vitest run
pnpm check              # svelte-check
cargo test --workspace  # Rust tests
pnpm licenses:check     # npm + cargo licence gate, regenerates THIRD_PARTY_LICENSES.md
pnpm tauri build --bundles deb,appimage   # Windows: --bundles nsis · Android: pnpm tauri android build --apk
```
