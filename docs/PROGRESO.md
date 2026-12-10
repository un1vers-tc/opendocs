# PROGRESO — opendocx

**Fase actual:** 0 (base), en revisión final · **Fable calls: 1/5** (1 = plan; Fase 0)

## Roles (cambio del usuario)
- `fable-advisor` escribió `docs/PLAN.md` (llamada 1/5); `architect` (opus, xhigh) lo comprobó ("PLAN checked", sin DOUBT)
- Fable solo vuelve a llamarse ante líneas `DOUBT:` (máx. 1 por fase, 5 en total)

## Hecho (Fase 0)
- 0.0–0.3 subagentes, SPEC, LICENSE, .gitignore, COMPLIANCE, CLAUDE.md, base Tauri v2 + Svelte 5 + Vite + TS, workspace Cargo `crates/{core,sync,export}` con tests de humo
- 0.7 shell: pestañas accesibles, tema morado claro/oscuro, skip-link, avisos aria-live, Ajustes con aviso Verifactu y privacidad
- 0.4 tests: `contrast.test.ts` (4.5:1 / 3:1 en ambos temas) y `Tabs.test.ts` (42 tests pasan)
- 0.5 `scripts/licenses.mjs` + `THIRD_PARTY_LICENSES.md` (109 npm, 405 crates, OK) · 0.6 `ci.yml` · 0.8 CSP + capacidades mínimas · 0.9 README, PRIVACIDAD, ACCESIBILIDAD
- Verificado: `pnpm check`, `pnpm test`, `pnpm build`, `cargo test --workspace`, `pnpm tauri build --debug --no-bundle` (la app arranca bajo xvfb); teclado y 200 % comprobados con navegador sin cabeza

- (Fase 1, adelantado) 1.1 `core::money` + `tests/fixtures/money.json` + `src/lib/money.ts`: mismos vectores en cargo test y Vitest
- (Fase 1, adelantado) 1.2 `core::validate` + `src/lib/validate.ts` (NIF/NIE/CIF, IBAN mod 97) con `tests/fixtures/validate.json`

- (Fase 1, adelantado) 1.3 `core::{db,error,hlc}`: rusqlite bundled, migración v1 (`migrations/001_init.sql`, todas las tablas + triggers de inmutabilidad), `Db::write` (transacción + sello hlc/local_seq), snapshot antes de migrar. Migraciones a mano con `user_version` (sin rusqlite_migration)

## En curso
- Revisión de la Fase 0 por el `architect` → `docs/REVIEW-phase0.md`

## Siguiente paso exacto
1. Corregir lo grave de `docs/REVIEW-phase0.md`, marcar COMPLIANCE.md, commit, línea `✔ Fase 0 terminada`
2. Fase 1 según PLAN §8: 1.4 `core::numbering` (contadores, lease, `issue()` + tests); 1.5 tests de los triggers (ya están en la migración v1); 1.6 comandos…

## Decisiones
- Diseño completo en `docs/PLAN.md` (talonario único para series fiscales, sync Noise sobre TCP, copia cifrada con age, PDF con Typst)
- **Firma (petición del usuario):** cada versión se instala encima de la anterior → APK siempre con el mismo keystore del usuario (fuera del repo), `versionCode` creciente, identificador fijo `es.opendocx.app`; tareas 3.15, 3.16, 5.8 del plan
- El proyecto está en la raíz del repo git; `target/` del workspace Cargo también en la raíz

## Problemas abiertos
- Sin acceso a GitHub en esta sesión (token de `gh` inválido, sin remoto): el repo público `un1vers-tc/opendocx` no está creado; commits solo locales
- Sin SDK de Android ni Windows aquí: esos builds van por CI y los verifica el usuario; el keystore de firma lo crea el usuario en su máquina
- Iconos de la app: todavía los de la plantilla de Tauri (cambiar en 5.7)
- Los hooks del plugin simple-workflow bloquean en Bash las descargas directas, los borrados recursivos y la lectura de la identidad de git; en Write, rutas absolutas del directorio personal
