# Review — Phase 4 ("Word y Excel": editor)

Scope: `git diff ce534bf..9bd88a4` (editor screen, ribbon, `.odoc`, spell-check, import/export,
`odoc.rs`, `spell.rs`, `editor_files.rs`, `crates/export` editor PDF + dictionary, licence script).
Line numbers are those of 9bd88a4. Not reported (known, being fixed): the exports ignoring the
document `style`. Out of scope: the spreadsheet.

Totals: BLOCKER 0 · HIGH 3 · MEDIUM 7 · LOW 15

## BLOCKER
None.

## HIGH

**H1 — Unsaved changes are thrown away when a save fails and the user leaves.**
`src/features/editor/EditorScreen.svelte:186-189` (`back()`), `:177-183` (unmount),
`src/features/editor/autosave.ts:36-41`. `flush()` resolves after a failed save. Then `back()`
calls `onclose()` and the text is gone. The same happens on a tab switch (App unmounts the
panel) and on auto-lock. Realistic triggers: document over 50 MiB (`odoc_too_big`; GIFs are
kept as they are up to 15 MB each, and base64 adds 33 %), output folder on a removed USB/network
drive, disk full. The real cause is never shown. The status always says «Se volverá a intentar
al seguir escribiendo», which is false for `odoc_too_big`.
Fix:
- Keep the last error in `createAutosave` (`lastError`). Show `errorMessage(lastError)` in the
  status line with `role="alert"`.
- In `back()`, if the status is still `error` after `flush()`, do not close. Open an alert
  dialog with «Guardar como…» (on phones: «Exportar a Word»), «Volver a intentar» and
  «Salir sin guardar».
- For unmounts you cannot stop (tab switch, lock), keep the unsaved snapshot in a module-level
  store in `EditorHome` and reopen it when the tab is shown again.
- Before `lockNow()`, write the snapshot with a forced `odoc_backup` (see M1).
- Check `serialize(...).length` against 50 MiB before calling `odoc_save` and say «Quita o
  reduce alguna imagen» straight away.
- Add a test: a save rejects, then «Volver a documentos» keeps the screen open.

**H2 — Spelling panel: «Cambiar por…» loses the keyboard focus.**
`src/features/editor/SpellPanel.svelte:91-104`, `:86-89`, `:169-170`. Replacing the word changes
the document, so `pending` becomes true. The panel shows «Revisando la ortografía…» and the
focused suggestion button is removed, so `focusFirst()` finds no `[data-first]` and the focus
falls to `<body>`. When the next word appears, nothing focuses it, because `focusedOnce` is
already true. The same happens after the last correction («No hay faltas…» has no
`[data-first]`). The test (`EditorScreen.test.ts:150-151`) does not check the focus after the
click.
Fix:
- Set a `wantFocus` flag in `use`, `ignore` and `add`.
- In `show()`, once the suggestions have loaded, focus `[data-first]`.
- If nothing can be focused, focus the panel (`tabindex="-1"`, already there) or «Cerrar
  ortografía». Never leave the focus on a removed node.
- Extend the test: after `click(fix)`, `document.activeElement` is inside the panel.

**H3 — Android: some documents can no longer be opened in the app.**
`src-tauri/src/odoc.rs:304-308` (`odoc_open` returns `not_supported` on mobile), `:380-384`
(`odoc_save_as`), `src/features/editor/EditorHome.svelte:145`, `:104-117`.
- On a phone, the only way back to a document is the recent list (10 entries). The 11th new
  document, or «Quitar de la lista», makes the older ones unreachable in the app.
- The confirmation «El archivo sigue en su carpeta» suggests they can be reopened, but «Abrir
  documento…» and «Guardar como…» only answer «Esto no se puede hacer en este dispositivo.»
  That message also gives no way forward (3.3.3).

Fix:
- On mobile, `odoc_open` lists the `*.odoc` files in the output folder (bounded, newest first)
  as «Todos mis documentos». The same `read_file`/`check` apply.
- Or accept an `<input type="file" accept=".odoc">` file through a new `odoc_import` command
  that copies it into the output folder and remembers it.
- Hide «Guardar como…» on phones, or turn it into «Guardar una copia» (new name in the output
  folder).
- Adapt the `forgotten` text to each platform.

## MEDIUM

**M1 — «Recuperar» a copy overwrites current work without keeping it.**
`EditorScreen.svelte:325-339`, `BackupsDialog.svelte:33-41`, `odoc.rs:428-446`.
- Copies are throttled to one every 5 min, so up to 5 min of current work is in no copy.
- Autosave then writes the restored text over the file.
- Ctrl+Z (suggested by `backups.restored`) brings back only the body text, not the title,
  header, footer, page or style, and only until the screen closes.

Fix: add `force: bool` to `odoc_backup` (skips the throttle; still keeps 10). Call it with the
current snapshot before applying a copy. Ask for confirmation («Lo que tienes ahora se guarda
como copia»). Change the message so it no longer relies on Ctrl+Z.

**M2 — Closing the window (desktop) or sending the app to the background (Android) can lose the
last edits.**
`EditorScreen.svelte:174-176`. On `pagehide`, an async IPC call is not guaranteed to finish
before the process exits. Android backgrounding fires `visibilitychange`, not `pagehide`.
Fix:
- Use `getCurrentWindow().onCloseRequested(async (e) => { e.preventDefault(); await
  autosave.flush(); if saved then destroy() else show the H1 dialog })`. Add the matching
  `core:window` permission.
- Also flush on `visibilitychange` when the page becomes hidden.

**M3 — .docx import: no limit on the unzipped size or the number of parts (zip bomb).**
`src/features/editor/io/import.ts:247-255`. Only the 50 MiB file size is checked. mammoth/JSZip
and PizZip then inflate everything in the web view, which can freeze or crash it, worst on a
phone. Phase 2 already has the guard in `src/lib/export/template.ts:160-181` (`MAX_PARTS` 2000,
`MAX_INFLATED` 100 MiB, read from the zip directory).
Fix: export that part as `checkZipSize(zip)`, call it before `docxToHtml` and `docxParts`, and
map it to `import_too_big`. Add a test with a zip whose directory declares more than 100 MiB.

**M4 — WCAG 3.2.2 On Input: the «Márgenes» list opens a dialog while you browse it with the
arrows.**
`src/features/editor/Ribbon.svelte:133-136`, `:248-253`. On a closed `<select>`, Up/Down fires
`change` for each step, so reaching «Personalizados» opens «Configurar página» without warning.
Fix: «Personalizados» is only displayed (`disabled`, shown when the margins are custom). Editing
stays on the «Configurar página…» button.

**M5 — WCAG 1.4.4: the document text cannot be enlarged.**
`EditorScreen.svelte:428-431`, `:617-624`.
- The text is sized in `pt` and the page width in `mm`, so the app text size (`html
  font-size` 125/150 %) does not change it.
- The window has no zoom (`zoomHotkeysEnabled` not set in `src-tauri/tauri.conf.json`).

Fix: add «Zoom» (100–200 %) in the status bar or the Diseño tab. Apply it with CSS `zoom` on
`.page`, start from the app text size, and enable `zoomHotkeysEnabled: true` on desktop.

**M6 — The misspelled word is not reliably announced.**
`SpellPanel.svelte:174-179`.
- `<p class="word" role="status">` is unmounted and mounted again with each word. A live region
  inserted together with its text is often not read (NVDA/Orca).
- The focused button is named «Cambiar por «casa»» and does not say which word is wrong.

Fix: keep one live region that is always mounted (like `said`) and set it in `show()` to ««kasa»
no está en el diccionario. Palabra 1 de 3.». Point the suggestions list to the word paragraph
with `aria-describedby`.

**M7 — Photo metadata (EXIF: GPS position, camera, date) goes into the document and every
export.**
`src/features/editor/images.ts:36-41`: JPEG/PNG of 1600 px or less are read byte for byte, and
they pass through unchanged into the PDF (`crates/export/src/editor.rs:274-286`), the .docx and
the HTML. A student sharing a paper can disclose where a photo was taken. This goes against
GDPR data minimisation.
Fix: always redraw JPEG/PNG through the canvas, which drops the metadata (keep EXIF orientation:
`createImageBitmap(file, { imageOrientation: "from-image" })`). Say so in `docs/PRIVACIDAD.md`.

## LOW

- **L1 — Test gaps.**
  - `src/features/editor/io/io.test.ts:40`: `toMatch(/PAGE/)` also matches `NUMPAGES`. Use
    `/<w:instrText[^>]*>\s*PAGE\s*</`.
  - The round trip only reads opendocx's own output. Add a small invented .docx saved by
    LibreOffice (PAGE field in the footer, EMF image, `javascript:` hyperlink, external image)
    as `tests/fixtures/`.
  - Add a Rust unit test that `known_path` refuses a path not in the recent list (the main path
    guard; `odoc.rs:237-243`).
  - Otherwise the .docx test is meaningful: it checks Heading1/2, `tblHeader`, `descr` alt text,
    numbering, Quote, `es-ES`, title, and a mammoth round trip.
- **L2 — «Guardado» is announced after every pause in typing.** `EditorScreen.svelte:125-133`,
  `:398`. Announce the first save, Ctrl+S and recovery after an error. Errors go through
  `role="alert"`.
- **L3 — Exported HTML: header, footer and borders use `GrayText`** (`io/html.ts:177-182`). It
  is #808080 (3.9:1 on white) in WebKit/older Chromium. Use explicit colours with a
  `prefers-color-scheme: dark` override, at least 4.5:1 for the text.
- **L4 — Decorative images.**
  - PDF: an image with `alt: none` is tagged as a Figure with no Alt. Wrap it in
    `pdf.artifact(...)` (`typst/documento.typ:99-106`).
  - .docx: an empty alt becomes `name="Imagen"` with an empty `descr` (`io/docx.ts:194`). Mark it
    decorative, or leave `name` empty and document the limitation.
- **L5 — «Guardar como…» keeps the same `id`.** The two files then share one
  `odoc-backups/<id>` folder and «Copias automáticas» mixes them (`EditorScreen.svelte:223-234`).
  Give the copy `crypto.randomUUID()` and update `meta.id`.
- **L6 — Automatic copies are never deleted.** `odoc-backups/<id>` stays after the document is
  deleted or forgotten (up to 10 × 50 MiB per document, `odoc.rs:388-400`). Prune folders whose
  newest copy is older than 90 days, or add «Borrar copias automáticas» in Ajustes → Privacidad.
- **L7 — File writing on Windows.**
  - `file_stem` (`odoc.rs:106-129`) and `file_name` (`editor_files.rs:55-79`) allow reserved
    Windows names (`CON`, `AUX`, `NUL`, `COM1`…). `create_unique` would then write to a device.
    Append `_` to those names.
  - `write_atomic` (`odoc.rs:137-150`) renames without `sync_all()` on the temporary file.
- **L8 — Dialog titles are lower-cased.** «Guardar como documento de word», «… documento pdf»
  (`editor_files.rs:111`). Write one Spanish title per format.
- **L9 — WCAG 2.5.3 label in name.** «Quitar de la lista» is named «Quitar «t» de la lista»
  (`EditorHome.svelte:173`). Use «Quitar de la lista: «t»».
- **L10 — Placeholders as the only visible labels.** The title, header and footer fields use the
  placeholder as their only visible label (`EditorScreen.svelte:382-391`, `:434-469`). Add small
  visible labels.
- **L11 — Unused command.** `editor_pick_import` is not used (the import goes through
  `<input type="file">`; `editor_files.rs:213-245`, `editorFiles.ts:35`). Remove it, so there is
  one command less exposed to the web view.
- **L12 — Export bytes and progress.**
  - Exports send the bytes as a JSON array of numbers (`editorFiles.ts:7-8`, `Array.from`), about
    4× the size. Send a raw IPC body instead.
  - A slow PDF export shows no progress and can be started twice (`EditorScreen.svelte:214-221`).
    Show «Creando el PDF…» and disable the button while it runs.
- **L13 — Mark attributes are not checked when a file is opened.** `sanitizeContent`
  (`odoc.ts:127-138`) passes `fontFamily`/`fontSize` from a crafted `.odoc` into inline CSS. CSP
  already blocks remote loads, but whitelist the values: FONTS stacks, `^\d{1,3}(\.\d)?pt$`,
  `textAlign` set, `LINE_SPACINGS`, indent 0–8, `isSafeHref`.
- **L14 — Animated GIFs.** They play without pause and ignore reduced motion
  (`images.ts:33`). Word and the PDF show only the first frame anyway, so convert GIFs to PNG on
  insert, which also covers M7.
- **L15 — Documentation and shortcuts.**
  - `docs/ACCESIBILIDAD.md` and `docs/PRIVACIDAD.md` do not cover the editor: Esc, F7,
    Ctrl+F/H/S; the personal dictionary, the class-paper name and the automatic copies, all
    local.
  - Bold/italic/underline show the Spanish glyphs N/K/S but their shortcuts are Ctrl+B/I/U.
    Add `Mod-n` and `Mod-k` aliases, or say it in the tooltips (Ctrl+S stays «Guardar»).

## Legal (docs/COMPLIANCE.md)
- RD 1619/2012: Facturas code untouched. Only `pdf.rs` adds Liberation Mono to the shared font
  book, which does not affect invoices.
- Verifactu: the diff has no «certificado/homologado/garantizado/Verifactu» wording. Nothing is
  sent to the AEAT.
- GDPR:
  - Network: none. Images must be `data:`, links never open in the app, and the CSP is unchanged
    (`connect-src` IPC only). The exported HTML has its own CSP, `default-src 'none'`.
  - Spell-check is local (spellbook). The personal dictionary and the author name are local
    settings. The .docx has an empty `creator`.
  - Gaps: M7 (EXIF), L6 (copies never deleted).
- Security:
  - Import: DOMPurify, then the TipTap schema, then `sanitizeContent`. Markdown has `html: false`.
    mammoth runs with `externalFileAccess: false`. Gap: M3.
  - Typst: user text never becomes markup and the template can read no file.
  - Rust: saving only to paths in the recent list, `.odoc` checks (format, version, safe id,
    50 MiB), backups refused while locked, ids limited to `[A-Za-z0-9-]`.
- Licences: all compatible with GPL-3.0-or-later.
  - TipTap/ProseMirror: MIT. dompurify: MPL-2.0 OR Apache-2.0. mammoth, lop, option and duck:
    BSD-2-Clause. markdown-it: MIT. jszip: MIT OR GPL-3.0+.
  - spellbook: MPL-2.0. Its text is in `THIRD_PARTY_NOTICES.txt` and its source URL in
    `dict/NOTICE.txt`.
  - RLA-ES es_ES: GPL-3.0+/LGPL-3.0+/MPL-1.1+, used under GPL. Its notice is in both
    THIRD_PARTY files.
  - The `PSF-2.0` allowance is acceptable: the FSF lists it as GPL-compatible, and argparse is
    CLI-only.
  - The `duck@0.1.12` override is pinned to that version, and its LICENSE file is BSD-2-Clause.
  - Liberation Mono is OFL. Arial is never bundled (the PDF test asserts it).

## WCAG 2.2 AA checklist (editor)
| Item | Result |
|---|---|
| Keyboard (2.1.1/2.1.2) | Ribbon = tablist + toolbars with roving tabindex. Esc leaves the text. Ctrl+F/H, F7, Esc close the panels. ✖ H2, M4 |
| Focus (2.4.3/2.4.7/2.4.11) | Global `:focus-visible` 3 px; the page and the panels are outlined. ✖ H2 (focus lost) |
| Labels (1.3.1/3.3.2/4.1.2) | Every select/input labelled; `aria-pressed` on toggles; textbox named and described. ~ L9, L10 |
| Status (4.1.3) | «Guardado», find count, panel actions, exports. ✖ M6; ~ L2 |
| Contrast / colour alone (1.4.3/1.4.11/1.4.1) | Theme tokens in light and dark. Pressed = border + bold; spelling = wavy underline; find = outline. ~ L3 (HTML export) |
| Text size / reflow (1.4.4/1.4.10) | Phone layout reflows. ✖ M5 |
| Targets (2.5.8) | Tool buttons ≥ 48 px, small field buttons 32 px. ✔ |
| Motion (2.3.3) | No animations. ~ L14 |
| Errors (3.3.1/3.3.3) | Dialogs show inline Spanish errors with an example. ✖ H1 (save error generic), H3 (phone message) |
| Language (3.1.1) | Editor `lang="es-ES"`, HTML `lang="es"`, .docx `es-ES`, PDF `/Lang(es-ES)` ✔ |
| Exported documents | .docx: real Heading 1–3, repeated header row, alt text ✔. PDF: tagged, title, language, alt, `table.header` ✔ ~ L4 |
