# PROGRESO — opendocx

**Fase actual:** 0 (base) · **Fable calls: 0/5**

## Hecho
- 0.0 Subagentes (`.claude/agents/`), `docs/SPEC.md` (prompt completo), LICENSE GPL-3.0, `.gitignore`, `docs/COMPLIANCE.md`
- 0.0 `docs/PLAN.md` escrito por el architect (sin DOUBT)
- 0.1 `CLAUDE.md`, `docs/PROGRESO.md`

## En curso
- 0.2 Base Tauri v2 + Svelte 5 + Vite + TS (sin SvelteKit)

## Siguiente paso exacto
1. Crear package.json, vite.config.ts, tsconfig.json, svelte.config.js, index.html, src/main.ts, src/app/App.svelte y `src-tauri/`; `pnpm install`
2. 0.3 workspace Cargo `crates/{core,sync,export}` · 0.4 tests de humo · 0.5 licencias · 0.6 ci.yml · 0.7 shell (3 pestañas, tema morado, claro/oscuro, skip-link, aria-live)
3. Build de verificación + revisión del architect → `docs/REVIEW-phase0.md`

## Decisiones
- Stack y diseño: ver `docs/PLAN.md` (SQLite/rusqlite, céntimos enteros, PDF con Typst, sync Noise sobre TCP, numeración con "lease" por serie)
- Svelte 5 + Vite plano (no SvelteKit): más simple
- El repo vive en `/home/user` (raíz del repo git)

## Problemas abiertos
- Sin acceso a GitHub en esta sesión (token de `gh` inválido, sin remoto): el repo público `un1vers-tc/opendocx` no está creado; los commits son locales
- Sin SDK de Android ni Windows aquí: esos builds se documentan + CI y los verifica el usuario
- Los hooks del plugin simple-workflow bloquean en Bash las descargas directas, los borrados recursivos y la lectura de la identidad de git
