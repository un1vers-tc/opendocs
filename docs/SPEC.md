# Project: opendocx

You are going to build **opendocx**, an open-source app with two parts:
1. A tool that creates invoice, quote and delivery-note templates for a self-employed drywall (pladur) contractor in Spain (my father).
2. A Word/Excel-style document and spreadsheet editor for me, a first-year IT systems administration student (ASIR).

**The whole user interface is in Spanish (Spain).** Code, comments and commit messages can be in English. The single-line status messages to me (section 0) must be in Spanish.

---

## 0. Token-saving rules (MANDATORY)

- **Do not write in the chat unless strictly necessary.** Write one single line when each phase ends, in this format: `✔ Fase N terminada — <what works> — siguiente: <what's next>`. Do not explain what you are about to do, do not summarise code, do not paste snippets in the chat. If something fails and you cannot solve it, write one line: `✖ <problem> — necesito: <what>`.
- Do not re-read files that are already in your context. Read only the parts you need (offset/limit).
- Use the subagents from section 2 and ask them for short answers: 10 lines at most, or have them write their report to a file and return only the path.
- Check whether something is already installed before installing it. Run full builds only to verify the end of a phase.
- Keep tests few and useful: invoice calculations, numbering, .docx export and sync.

## 1. Save progress in case my Pro plan usage runs out (MANDATORY)

My Claude Pro usage may run out in the middle of the work. So that I can resume later without losing anything:

- Work in small tasks. **After every task**, however small:
  1. Update `docs/PROGRESO.md` with the current phase, tasks done, task in progress, the exact next step, decisions taken, open problems and the `Fable calls: N/5` counter. Keep it to 40 lines at most; condense older entries.
  2. Make a commit with a clear message (`feat: ...`, `fix: ...`, `docs: progress ...`).
- Never go more than a few minutes of work without a commit.
- If you notice the context getting full, update `docs/PROGRESO.md` and commit before continuing.
- **To resume**, I will type: `Read CLAUDE.md and docs/PROGRESO.md and continue`. Those two files must be enough to pick up exactly where you left off.
- Create `CLAUDE.md` at the start with a short summary of this prompt (60 lines at most): goal, stack, token-saving rules, progress rules, compliance rules, folder structure, build and test commands. That way I never need to paste this prompt again.

## 2. Models and subagents (keep Fable usage low)

Fable is billed in paid credits on my plan, so it is used **only as a last-resort advisor when Opus is in doubt**. Everything else runs on my plan's normal usage (Sonnet and Opus).

Create these subagents in `.claude/agents/`:

- `architect.md`, with `model: opus`. **Use it in two cases:**
  1. At the start: write the full plan to `docs/PLAN.md` (architecture, libraries, data model, phases and tasks, compliance checklist) and return only "PLAN ready".
  2. At the end of each phase: review that phase's diff and write `docs/REVIEW-phaseN.md` with issues ordered by severity, including legal and accessibility issues. Return at most 5 lines.
  Give it only the files it needs, never the whole repository.
  When the architect or the expert is **genuinely unsure**, they must say so explicitly in their report with a line starting `DOUBT:` followed by one precise question. Do not invent doubts; if they are confident, there is no `DOUBT:` line.
- `fable-advisor.md`, with `model: fable` and `effort: high`. **Call it only when a `DOUBT:` line appears** and the doubt is about one of these:
  - an architecture or data-model decision that would be expensive to change later (for example offline numbering or the sync design);
  - security or encryption of the sync and backups;
  - a legal or accessibility point where the rules are unclear;
  - a bug that the `expert` could not fix after two attempts.
  Rules for calling it:
  - Send it **one precise question** plus only the minimal files or excerpts it needs, never the whole repository.
  - It writes its answer to `docs/FABLE-N.md` and returns at most 5 lines with the decision.
  - **At most 1 call per phase and 5 calls in total.** Before each call, check the counter in `docs/PROGRESO.md` (line `Fable calls: N/5`) and update it after the call. If the limit is reached, let the `architect` decide and note the doubt in `docs/PROGRESO.md` so I can decide later.
  - If a Fable call fails because there are no usage credits, do not retry: let the `architect` decide, note it in `docs/PROGRESO.md`, and continue.
- `expert.md`, with `model: opus`. For the hard parts:
  - .docx and .dotx import and export (especially importing my father's current Word template while keeping its layout);
  - phone ↔ PC sync and its encryption;
  - the Tauri setup for Android (APK) and Windows (.exe);
  - .xlsx export;
  - any bug not fixed after two attempts.
- You handle everything else (screens, forms, styles, simple tests, docs). I will start the session with `/model sonnet`.

## 3. What the app is

### Platforms
- **Tauri v2**, one codebase for everything:
  - **Android APK**, for my father's phone;
  - **Windows .exe**, for my father's PC;
  - **Linux .deb or AppImage**, for me (Ubuntu LTS at home, Debian 12 with Xfce at school).
- Keep the frontend simple and maintainable (for example Svelte or Vue with Vite). Choose in the plan and justify it in one line.

### Phone ↔ PC communication
- The APK and the .exe sync with each other, **with no cloud server**.
  - **Main option: local Wi-Fi.** The PC shows a QR code with its IP, port and a pairing token. The phone scans it and the devices are paired. From then on, they sync automatically whenever the app is opened on the same Wi-Fi (there is also a "Sincronizar" button).
  - The connection must be encrypted with a key derived from the pairing. Only paired devices can sync, and pairings can be revoked.
  - **Fallback option:** "Exportar copia" / "Importar copia", a single password-encrypted file that can be shared over WhatsApp, a cable or Google Drive.
- Synced data: the contractor's details, clients, job catalogue, issued documents, payment status and numbering counters.
- **Invoice numbers must never be duplicated.** Design how to prevent it while working offline (for example a separate series per device, or number reservation) and explain it in `docs/PLAN.md`.

### Tab 1: "Facturas y albaranes" (for my father)
The interface is for someone who is not comfortable with computers: big buttons, few options on screen, large text, and "➕ Nueva factura" as the first thing he sees.

- **First-run wizard:** my father enters his details inside the app: name or business name, NIF, address, phone, email, IBAN and logo. They are stored in the local settings, **never in the code**, and can be edited later in Ajustes.
- **Documents:** invoice (factura), quote (presupuesto), delivery note (albarán) and corrective invoice (factura rectificativa).
- **Automatic numbering** in the format `2026-001`. Corrective invoices have their own series (`R-2026-001`) and must reference the original invoice and the reason.
- **Lines:** description, quantity, unit (m², linear metre, hours, units) and price. The line amount is calculated automatically.
- **Taxes:**
  - VAT selectable **per invoice**: 21% by default, 10% (home renovation), and reverse charge / inversión del sujeto pasivo (0% VAT, with the required legal wording printed).
  - Optional IRPF withholding: 0%, 1%, 7% or 15%. Default 0%, configurable in Ajustes.
  - Tax base, VAT, IRPF and total are calculated automatically and always rounded to 2 decimals.
- **Client book:** name, NIF and address, with autocomplete while typing.
- **Catalogue of usual jobs** with price and unit (for example "Tabique pladur 15 mm — m² — X €").
- **Duplicate** any document, and **turn a quote into an invoice** with one click.
- **Payment tracking:** mark each invoice as paid or pending, with a filterable list.
- **Report for the accountant (gestoría):** export an **.xlsx per quarter** with number, date, client, NIF, base, VAT, IRPF, total and status.
- **Payment details** on the invoice: IBAN and an optional due date.
- **Export** every document to **.docx** (Word), **.dotx** (Word template), **PDF**, and opendocx's own template format (JSON) for reuse.
- **Import my father's current Word template** (.docx) and use its layout as the base of the opendocx template.
- **Saving:** documents are stored locally. On the PC the destination folder for PDFs and .docx can be chosen; by default it is the Google Drive for desktop folder if it exists. On the phone there is a "Compartir" button (WhatsApp, Drive, email).
- An issued invoice can never be deleted. It can only be cancelled with a corrective invoice, or archived.

### Tab 2: "Word y Excel" (for me)
- **Word-style document editor:**
  - bold, italic, underline, fonts, sizes, alignment and justify, line spacing, lists, indents;
  - insert images, tables, links and code blocks;
  - Spanish spell-check, find and replace, word count, undo and redo;
  - Markdown-style shortcuts ("# " for a heading, "- " for a list);
  - continuous page view;
  - editable header and footer;
  - Word-style ribbon with tabs (Inicio, Insertar, Diseño, Exportar);
  - light and dark theme with a toggle; purple as the main colour;
  - autosave when the user stops typing, a recent-documents list, and automatic backups to a local folder.
  - One-click **"Trabajo de clase" template**: Arial 12, 1.5 line spacing, justified text, bold section headings, header with my name (configurable) and footer with "página X de Y".
  - Open .docx, .txt and Markdown. Export to PDF, .docx, .dotx and HTML.
- **Simple Excel-style spreadsheet:** cells, basic formulas (SUMA, PROMEDIO, arithmetic), number and currency formats. Open and export .xlsx and CSV.
- **AI (final phase, optional):** "Corregir" and "Resumir" buttons. The user enters their own API key in Ajustes; it is stored locally and never in the repository.

## 4. Legal compliance (Spain, EU and USA)

Build the app so that it follows these rules. Add a `docs/COMPLIANCE.md` checklist that the `architect` verifies at the end of each phase. **Do not claim in the app or README that it is "certified" or "legally guaranteed"**; it is a tool that helps the user, who remains responsible for what they issue.

### Spanish invoicing law
- **Reglamento de facturación (Real Decreto 1619/2012):** every invoice includes the mandatory fields: number and series, issue date, the operation date if it differs, issuer and recipient name, NIF and address, description of the operations, tax base, VAT rate and amount (or the exemption / reverse-charge wording), and total. Corrective invoices identify the original invoice. Numbering is correlative within each series.
- **Verifactu (Real Decreto 1007/2023, anti-fraud invoicing-software rules):** opendocx is **not** certified invoicing software. It generates Word and PDF templates that the user reviews and issues. Do not present it as certified software and do not build features that would make it count as one (for example, do not send records to the tax agency). Add a discreet notice in Ajustes and in the README: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar." Keep the design ready to add Verifactu compliance later as a separate module.
- Keep the IRPF and reverse-charge options configurable rather than hardcoded, because they depend on the contractor's tax situation.

### Data protection (GDPR / RGPD and Spain's LOPDGDD)
- **Privacy by design and by default:** all data (clients, invoices, NIFs, IBAN) stays on the user's devices. No telemetry, no analytics, no ads, and no network connections except local Wi-Fi sync and the optional AI feature that the user turns on.
- Data is encrypted at rest where reasonable (at least backups and sync), and the app can be locked with a PIN or the device's own lock.
- Users can **export all their data** (portability) and **delete a client's personal data** (right to erasure). Keep the tax-required invoice data, with a clear warning about the legal retention period.
- Before the AI feature sends any text to an external API, show a clear notice and ask for explicit consent.
- Include a short privacy notice in Spanish (`docs/PRIVACIDAD.md` and a screen in Ajustes) explaining what is stored and where.

### USA
- No data collection, so there are no privacy-law obligations from tracking (CCPA/CPRA and similar). Keep it that way.
- Accessibility to the same WCAG 2.2 AA level required by Section 508 and commonly applied under the ADA (see below).
- The encryption used must be standard, published open-source libraries (for example libsodium or the platform's crypto); no custom cryptography.

### Open-source licences
- The project licence is **GPL-3.0** (or MIT if you justify it in the plan).
- Every dependency must have a licence compatible with it. Generate a `THIRD_PARTY_LICENSES.md` file and fail the build or review if an incompatible licence appears.
- Fonts: do not bundle Arial (it is proprietary). Use the system's Arial when available, with a metric-compatible fallback such as Liberation Sans or Arimo.

## 5. Accessibility (mandatory)

Target **WCAG 2.2 level AA**, which is the reference for the European Accessibility Act, the EN 301 549 standard, Spain's accessibility rules and US Section 508 / ADA.

- Everything works **with the keyboard alone**, with a visible focus indicator and a logical tab order.
- Full **screen-reader** support: semantic HTML, labels on every form field, ARIA only where it is needed, and announced changes (for example "Factura guardada"). Test with Orca (Linux), NVDA (Windows) and TalkBack (Android).
- **Colour contrast** at least 4.5:1 for text and 3:1 for UI elements, in both light and dark themes. Never use colour alone to convey information (for example paid / pending also has text or an icon).
- Text can be enlarged to 200% without breaking the layout. Follow the system font size on Android.
- Touch targets at least 24×24 px (aim for 44×44 px in the "Facturas" tab).
- Clear, plain-language error messages next to the field, with instructions to fix them.
- Respect "reduce motion" and avoid flashing content.
- Generated PDFs should be **tagged/accessible PDFs** where the library allows it (title, language, reading order). Exported .docx files use real headings and table headers.
- Add an accessibility statement in Spanish (`docs/ACCESIBILIDAD.md`) and check the app against the WCAG 2.2 AA checklist at the end of each phase (the `architect` includes it in the review).

## 6. Phases (in this order)

1. **Phase 0, plan:** the `architect` writes `docs/PLAN.md`. Create `CLAUDE.md`, `docs/PROGRESO.md`, `docs/COMPLIANCE.md`, `.gitignore`, the licence and the Tauri v2 base structure.
2. **Phase 1, invoices on the PC:** first-run wizard, clients, catalogue, invoice, quote, delivery note, corrective invoice, calculations, numbering, PDF and .docx export. **This is the most important phase.**
3. **Phase 2, Word templates:** import his .docx template, .dotx export, payment tracking and quarterly .xlsx report.
4. **Phase 3, phone and sync:** APK build, phone-friendly UI, QR pairing and Wi-Fi sync, encrypted backup file.
5. **Phase 4, editor:** the "Word y Excel" tab with the "Trabajo de clase" template.
6. **Phase 5, extras:** spreadsheet, optional AI, polish and a final accessibility and compliance audit.

At the end of each phase: commit, `architect` review, fix the serious issues in `docs/REVIEW-phaseN.md`, update `docs/PROGRESO.md`, and write the line `✔ Fase N terminada…`.

## 7. Open source and security

- **Public** GitHub repository (user `un1vers-tc`).
- **Never commit:** invoices, clients, the contractor's details, IBAN, personal logos, backups or API keys. Add all of it to `.gitignore` from the first commit (`/data`, `*.opendocx-backup`, `.env`, etc.). App data lives in the operating system's user-data directory, outside the repository.
- Test data must be invented.
- Write a `README.md` in Spanish: what it is, screenshots, how to build on Ubuntu, Windows and Android, and the Verifactu notice.

## 8. Start now

Launch the `architect` subagent for Phase 0 and follow the rules in sections 0, 1, 4 and 5 throughout the work.
