# PROGRESO — opendocx

**Fase actual:** 1 (facturas en el PC) · Fase 0 terminada y revisada · **Fable calls: 1/5** (1 = plan, Fase 0)

## Roles
- `fable-advisor` escribió `docs/PLAN.md` (llamada 1/5); `architect` (opus, xhigh) lo comprobó y revisa cada fase
- Fable solo vuelve a llamarse ante líneas `DOUBT:` (máx. 1 por fase, 5 en total)

## Hecho
- **Fase 0:** base Tauri v2 + Svelte 5 + Vite + TS, workspace Cargo `crates/{core,sync,export}`, shell (pestañas, tema morado claro/oscuro, avisos aria-live), CSP y permisos mínimos, licencias (`pnpm licenses:check`), CI (check, tests, fmt, clippy, licencias), README, PRIVACIDAD, ACCESIBILIDAD
- **Revisión Fase 0** (`docs/REVIEW-phase0.md`: 0 BLOCKER, 0 HIGH): corregidos M1, M3–M8 y L1–L4, L6, L7, L9–L12, L14; M2 a medias (LICENSE y lista de terceros van en el instalador + copyright en «Acerca de»; textos completos = tarea 5.8b)
- **Fase 1:** 1.1 `core::money` + `src/lib/money.ts` (vectores comunes en `tests/fixtures/money.json`) · 1.2 `core::validate` + `src/lib/validate.ts` (NIF/NIE/CIF, IBAN) · 1.3 `core::{db,error,hlc}` + `migrations/001_init.sql` (todas las tablas y triggers de inmutabilidad; migraciones a mano con `user_version`)

## En curso
- 1.4 `crates/core/src/model.rs` escrito (sin declarar aún en `lib.rs`, sin commit)

## Siguiente paso exacto
1. Declarar `pub mod model;` y escribir `settings.rs` (issuer/tax/invoice como una clave JSON por grupo, `initialize_installation` crea `installation_id` + lease), `clients.rs`, `catalogue.rs`, `documents.rs` (borradores, `issue()` con talonario y contadores, rectificativa, duplicar, pago, archivo, lista); deps nuevas: `chrono` (fechas, hoy), `sha2` (content_hash)
2. Tests 1.4/1.5: correlativo, orden de fechas, cambio de año, no titular rechazado, índice único, triggers (editar/borrar emitida falla; pago y archivo sí)
3. 1.6 comandos Tauri + `src/lib/api/*` + mensajes de error en español; después 1.7 kit de UI…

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
