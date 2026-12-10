# PROGRESO — opendocx

**Fase actual:** 1 (facturas en el PC) · Fase 0 terminada y revisada · **Fable calls: 1/5** (1 = plan, Fase 0)

## Roles
- Roles de las primeras instrucciones (`docs/SPEC.md` §2, petición del usuario): `architect` (opus) plan + revisión de cada fase; `expert` (opus) para lo difícil; sesión principal con `/model sonnet`
- `fable-advisor` solo como último recurso ante líneas `DOUBT:` (máx. 1 por fase, 5 en total; la 1 se gastó en el plan)

## Hecho
- **Fase 0:** base Tauri v2 + Svelte 5 + Vite + TS, workspace Cargo `crates/{core,sync,export}`, shell (pestañas, tema morado claro/oscuro, avisos aria-live), CSP y permisos mínimos, licencias (`pnpm licenses:check`), CI (check, tests, fmt, clippy, licencias), README, PRIVACIDAD, ACCESIBILIDAD
- **Revisión Fase 0** (`docs/REVIEW-phase0.md`: 0 BLOCKER, 0 HIGH): corregidos M1, M3–M8 y L1–L4, L6, L7, L9–L12, L14; M2 a medias (LICENSE y lista de terceros van en el instalador + copyright en «Acerca de»; textos completos = tarea 5.8b)
- **Fase 1 (núcleo):** 1.1 `core::money` + `src/lib/money.ts` (vectores comunes en `tests/fixtures/money.json`) · 1.2 `core::validate` + `src/lib/validate.ts` (NIF/NIE/CIF, IBAN) · 1.3 `core::{db,error,hlc}` + `migrations/001_init.sql` (todas las tablas y triggers de inmutabilidad; migraciones a mano con `user_version`)

## En curso
- Nada a medias. Núcleo de facturas completo: 1.4 `core::{model,settings,clients,numbering,documents,audit}` y 1.5 pruebas en `crates/core/tests/invoicing.rs` (correlativo, orden de fechas, cambio de año, no titular rechazado, índice único, triggers, rectificativa `R-`, ISP, serie de recuperación `B-`)

## Siguiente paso exacto
1. 1.6 comandos Tauri en `src-tauri/src/` (estado con `Mutex<Db>` en el directorio de datos de la app; ajustes, clientes, catálogo, documentos, `issue_problems`) + `src/lib/api/*` + mensajes de error en español (`field`/`code` → texto llano en `es.ts`)
2. 1.7 kit de UI (Field, Button, Dialog, Combobox, Table + prueba axe) → 1.8 asistente de primer uso → 1.9–1.16 pantallas y flujos
3. 1.17 PDF Typst, 1.18 .docx (subagente `expert`), 1.19–1.22

## Decisiones
- Diseño completo en `docs/PLAN.md` (talonario único para series fiscales, sync Noise sobre TCP, copia cifrada con age, PDF con Typst)
- **Firma (petición del usuario):** cada versión se instala encima de la anterior → APK siempre con el mismo keystore del usuario (fuera del repo), `versionCode` creciente, identificador fijo `es.opendocx.app`; tareas 3.15, 3.16, 5.8
- Para emitir una factura se exige nombre, NIF y dirección del cliente (lectura más segura del RD 1619/2012)
- El proyecto está en la raíz del repo git; `target/` del workspace Cargo también

## Problemas abiertos
- Sin acceso a GitHub en esta sesión (token de `gh` inválido, sin remoto): el repo público `un1vers-tc/opendocx` no está creado; commits solo locales
- Sin SDK de Android ni Windows aquí: esos builds van por CI y los verifica el usuario; el keystore lo crea el usuario en su máquina
- Pendiente de la revisión: L5 hecho pero sin probar en Windows/Android; L8 (`rust-version` 1.80 sin verificar); L13 (fijar acciones de CI por SHA)
- Iconos de la app: todavía los de la plantilla de Tauri (5.7)
- Los hooks del plugin simple-workflow bloquean en Bash descargas directas, borrados recursivos y lectura de la identidad de git; en Write, rutas absolutas del directorio personal
