# Compliance checklist — opendocx

Verified by the `architect` at the end of every phase (`docs/REVIEW-phaseN.md`).
Legend: `[ ]` pending · `[x]` done and verified · `[~]` partial (note the gap).

> opendocx is a tool that generates templates. It is **not** certified or legally
> guaranteed software; the user remains responsible for what they issue.

## 1. Spanish invoicing — RD 1619/2012
- [ ] Number and series on every invoice; correlative within each series, no gaps created by the app
- [ ] Issue date; operation date when it differs
- [ ] Issuer: name / business name, NIF, address
- [ ] Recipient: name / business name, NIF, address
- [ ] Description of the operations (lines: description, quantity, unit, unit price)
- [ ] Tax base, VAT rate and VAT amount per rate
- [ ] Reverse charge: 0 % VAT with the wording "Inversión del sujeto pasivo" (art. 84.Uno.2.º f) Ley 37/1992)
- [ ] IRPF withholding shown separately when applied (configurable: 0 / 1 / 7 / 15 %)
- [ ] Total; all amounts rounded to 2 decimals
- [ ] Corrective invoice: own series `R-`, references original number + date, states the reason
- [ ] Issued invoices cannot be deleted or edited — only corrected (rectificativa) or archived
- [ ] Numbers never duplicated across devices (offline numbering design, see PLAN.md)
- [ ] VAT / IRPF / reverse-charge options are settings, not hardcoded

## 2. Verifactu — RD 1007/2023
- [x] No "certified", "homologado", "Verifactu" or "legally guaranteed" claim in app, README or store text (phase 0; re-scan every phase)
- [x] No submission of records to AEAT, no hash chaining presented as compliance
- [x] Notice in Ajustes and README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar."
- [ ] Design keeps a seam for a future, separate Verifactu module

## 3. Data protection — GDPR / LOPDGDD
- [~] All data stays on the user's devices (OS user-data dir, outside the repo) — shell stores only the theme in WebView storage; no DB yet
- [x] No telemetry, analytics or ads; no network except local Wi-Fi sync and opt-in AI (CSP `connect-src` = IPC only; re-check when sync/AI land)
- [ ] Backups and sync encrypted (standard libraries, no custom crypto)
- [ ] App lock with PIN or device lock
- [ ] Export all data (portability)
- [ ] Erase a client's personal data; keep tax-required invoice data, with retention warning
- [ ] AI: clear notice + explicit consent before any text leaves the device; API key stored locally only
- [~] Privacy notice: `docs/PRIVACIDAD.md` + screen in Ajustes — stubs exist; wording gaps in REVIEW-phase0 M3

## 4. USA
- [x] No data collection of any kind (no CCPA/CPRA obligations from tracking)
- [~] WCAG 2.2 AA (Section 508 / ADA reference level) — see section 6; shell only
- [ ] Encryption only through published open-source libraries

## 5. Open-source licences
- [x] Project licence GPL-3.0-or-later (`LICENSE`)
- [~] `THIRD_PARTY_LICENSES.md` generated; licence check script fails on incompatible licences — passes in CI (Linux); fails open on Windows paths (M1); full notice texts not shipped yet (M2)
- [~] Arial not bundled; system Arial with Liberation Sans / Arimo fallback — UI font stack only; documents/exports not built yet
- [~] No secrets, personal data, real invoices or logos in the repository (`.gitignore`) — none tracked today; `.gitignore` gaps in REVIEW-phase0 M7

## 6. Accessibility — WCAG 2.2 AA
- [~] 2.1.1 / 2.1.2 Everything operable by keyboard, no traps — shell only
- [~] 2.4.3 / 2.4.7 / 2.4.11 Logical focus order, visible focus, focus not obscured — shell only; toast stacking risk (M5)
- [~] 1.3.1 / 4.1.2 Semantic HTML, labels on every field, ARIA only where needed — shell only; no fields yet
- [~] 4.1.3 Status messages announced (e.g. "Factura guardada") — Toaster live region in place; no real messages yet
- [~] 1.4.3 / 1.4.11 Contrast ≥ 4.5:1 text, ≥ 3:1 UI, light and dark themes — tokens tested; shell only
- [~] 1.4.1 Colour never the only cue (paid / pending has text + icon) — shell only (tabs, toasts); no payment status yet
- [~] 1.4.4 / 1.4.10 Text to 200 % and reflow without loss; follows Android font size — shell in Chromium at 360 px; Android not checked
- [~] 2.5.8 Targets ≥ 24×24 px (44×44 px in "Facturas") — shell only
- [ ] 3.3.1 / 3.3.3 Plain-language errors next to the field, with a fix suggestion
- [~] 2.3.1 / 2.3.3 No flashing; respects reduced motion — shell only
- [~] 3.1.1 `lang="es"` in app, exported HTML, PDF and .docx — app, PDF (`/Lang es`) and .docx (`w:lang es-ES`); HTML export not built
- [x] Exported PDF: title, language, reading order (tagged where the library allows) — Typst tagged PDF, `crates/export/tests/pdf.rs`
- [x] Exported .docx: real headings and table header rows — `src/lib/export/docx.test.ts`
- [~] `docs/ACCESIBILIDAD.md` statement; manual test notes for Orca, NVDA, TalkBack — statement exists (tense fix M4); screen-reader notes pending

## 7. Questions for the gestor
The safest design is in place for each point below, but the user's gestor decides. The same
questions are in README.md («Preguntas para tu gestor»), in plain Spanish.
1. Whether storing invoice records in opendocx makes it a "sistema informático de facturación" under RD 1007/2023 once that obligation starts for the self-employed, and what to use then.
2. The recovery series opened when a lost device held the numbering (`B-2026-001`, `RB-2026-001`) and the per-device numbering of quotes and delivery notes.
3. The IRPF rate, and when reverse charge (inversión del sujeto pasivo) or 10 % VAT applies; the exact wording of both legends (editable in Ajustes).
4. Rectification "por diferencias" (a corrective invoice with negative amounts that references the original and the reason).
5. How long to keep invoices and what to do after that period (there is no in-app purge).
6. Whether full invoices with the client's name, NIF and address are always needed (opendocx requires them to issue), or simplified invoices would sometimes be allowed.
