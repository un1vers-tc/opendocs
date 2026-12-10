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
- [ ] No "certified", "homologado", "Verifactu" or "legally guaranteed" claim in app, README or store text
- [ ] No submission of records to AEAT, no hash chaining presented as compliance
- [ ] Notice in Ajustes and README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar."
- [ ] Design keeps a seam for a future, separate Verifactu module

## 3. Data protection — GDPR / LOPDGDD
- [ ] All data stays on the user's devices (OS user-data dir, outside the repo)
- [ ] No telemetry, analytics or ads; no network except local Wi-Fi sync and opt-in AI
- [ ] Backups and sync encrypted (standard libraries, no custom crypto)
- [ ] App lock with PIN or device lock
- [ ] Export all data (portability)
- [ ] Erase a client's personal data; keep tax-required invoice data, with retention warning
- [ ] AI: clear notice + explicit consent before any text leaves the device; API key stored locally only
- [ ] Privacy notice: `docs/PRIVACIDAD.md` + screen in Ajustes

## 4. USA
- [ ] No data collection of any kind (no CCPA/CPRA obligations from tracking)
- [ ] WCAG 2.2 AA (Section 508 / ADA reference level) — see section 6
- [ ] Encryption only through published open-source libraries

## 5. Open-source licences
- [ ] Project licence GPL-3.0-or-later (`LICENSE`)
- [ ] `THIRD_PARTY_LICENSES.md` generated; licence check script fails on incompatible licences
- [ ] Arial not bundled; system Arial with Liberation Sans / Arimo fallback
- [ ] No secrets, personal data, real invoices or logos in the repository (`.gitignore`)

## 6. Accessibility — WCAG 2.2 AA
- [ ] 2.1.1 / 2.1.2 Everything operable by keyboard, no traps
- [ ] 2.4.3 / 2.4.7 / 2.4.11 Logical focus order, visible focus, focus not obscured
- [ ] 1.3.1 / 4.1.2 Semantic HTML, labels on every field, ARIA only where needed
- [ ] 4.1.3 Status messages announced (e.g. "Factura guardada")
- [ ] 1.4.3 / 1.4.11 Contrast ≥ 4.5:1 text, ≥ 3:1 UI, light and dark themes
- [ ] 1.4.1 Colour never the only cue (paid / pending has text + icon)
- [ ] 1.4.4 / 1.4.10 Text to 200 % and reflow without loss; follows Android font size
- [ ] 2.5.8 Targets ≥ 24×24 px (44×44 px in "Facturas")
- [ ] 3.3.1 / 3.3.3 Plain-language errors next to the field, with a fix suggestion
- [ ] 2.3.1 / 2.3.3 No flashing; respects reduced motion
- [ ] 3.1.1 `lang="es"` in app, exported HTML, PDF and .docx
- [ ] Exported PDF: title, language, reading order (tagged where the library allows)
- [ ] Exported .docx: real headings and table header rows
- [ ] `docs/ACCESIBILIDAD.md` statement; manual test notes for Orca, NVDA, TalkBack
