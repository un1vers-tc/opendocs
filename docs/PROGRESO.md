# PROGRESO — opendocx

**Fase actual:** 0 (base) · **Fable calls: 0/5**

## Hecho
- 0.0 Subagentes (`.claude/agents/`), `docs/SPEC.md` (prompt completo), LICENSE GPL-3.0, `.gitignore`, `docs/COMPLIANCE.md`
- 0.0 `docs/PLAN.md` escrito por el architect (sin DOUBT)
- 0.1 `CLAUDE.md`, `docs/PROGRESO.md`

- 0.2 Base Tauri v2 + Svelte 5 + Vite + TS; 0.3 workspace Cargo `crates/{core,sync,export}` con tests de humo (pasan); `cargo build -p opendocx` compila
- Librerías de sistema de Tauri instaladas en este contenedor (apt)

## En curso (interrumpido por el usuario)
- 0.7 Shell: escritos `src/lib/ui/{theme.css,theme.svelte.ts,toast.svelte.ts,Toaster.svelte}` y `src/lib/i18n/es.ts`

## Siguiente paso exacto
1. Quitar el `<script>` en línea de `index.html` (el tema se inicia en `src/main.ts` con `initTheme()`)
2. Escribir `src/main.ts`, `src/vite-env.d.ts`, `src/app/App.svelte`, `src/lib/ui/{Tabs,ThemeToggle}.svelte`, `src/lib/api/app.ts`, `src/features/{facturas/FacturasHome,editor/EditorHome,ajustes/Ajustes}.svelte`
3. Tests: `src/lib/ui/contrast.test.ts` (lee theme.css, exige 4.5:1 / 3:1) y `Tabs.test.ts` (flechas, Inicio/Fin); `pnpm check && pnpm test && pnpm build`
4. 0.5 `scripts/licenses.mjs` (pnpm licenses + cargo metadata → THIRD_PARTY_LICENSES.md, falla si licencia no permitida) · 0.6 `.github/workflows/ci.yml` · stubs `docs/PRIVACIDAD.md`, `docs/ACCESIBILIDAD.md`, `README.md`
5. Revisión del architect (subagente `architect`, ya registrado) → `docs/REVIEW-phase0.md`

## Decisiones
- Stack y diseño: ver `docs/PLAN.md` (SQLite/rusqlite, céntimos enteros, PDF con Typst, sync Noise sobre TCP, numeración con "lease" por serie)
- Svelte 5 + Vite plano (no SvelteKit): más simple
- El repo vive en `/home/user` (raíz del repo git)

- **Firma (petición del usuario):** las versiones deben poder instalarse encima de la anterior → APK firmado siempre con el mismo keystore propio (fuera del repo; `keystore.properties` ignorado; secretos en CI), `versionCode` creciente, mismo identificador `es.opendocx.app` en Windows/Linux. Se implementa en Fase 3 (Android) y Fase 5 (release.yml); añadir al PLAN en la revisión del architect

## Problemas abiertos
- Sin acceso a GitHub en esta sesión (token de `gh` inválido, sin remoto): el repo público `un1vers-tc/opendocx` no está creado; los commits son locales
- Sin SDK de Android ni Windows aquí: esos builds se documentan + CI y los verifica el usuario
- Los hooks del plugin simple-workflow bloquean en Bash las descargas directas, los borrados recursivos y la lectura de la identidad de git
