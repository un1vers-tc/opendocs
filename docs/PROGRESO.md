# PROGRESO — opendocx

**Fase actual:** 1 (facturas en el PC) · Fase 0 terminada y revisada · **Fable calls: 1/5** (1 = plan, Fase 0)

## Roles
- Roles de las primeras instrucciones (`docs/SPEC.md` §2, petición del usuario): `architect` (opus) plan + revisión de cada fase; `expert` (opus) para lo difícil; sesión principal con `/model sonnet`
- `fable-advisor` solo como último recurso ante líneas `DOUBT:` (máx. 1 por fase, 5 en total; la 1 se gastó en el plan)

## Hecho
- **Fase 0:** base Tauri v2 + Svelte 5 + Vite + TS, workspace Cargo `crates/{core,sync,export}`, shell (pestañas, tema morado claro/oscuro, avisos aria-live), CSP y permisos mínimos, licencias (`pnpm licenses:check`), CI (check, tests, fmt, clippy, licencias), README, PRIVACIDAD, ACCESIBILIDAD
- **Revisión Fase 0** (`docs/REVIEW-phase0.md`: 0 BLOCKER, 0 HIGH): corregidos M1, M3–M8 y L1–L4, L6, L7, L9–L12, L14; M2 a medias (LICENSE y lista de terceros van en el instalador + copyright en «Acerca de»; textos completos = tarea 5.8b)
- **Fase 1 (núcleo):** 1.1 `core::money` + `src/lib/money.ts` (vectores comunes en `tests/fixtures/money.json`) · 1.2 `core::validate` + `src/lib/validate.ts` (NIF/NIE/CIF, IBAN) · 1.3 `core::{db,error,hlc}` + `migrations/001_init.sql` · 1.4–1.5 numeración, emisión, rectificativas, inmutabilidad · 1.6 comandos Tauri + API tipada + errores en español · 1.7 kit de UI accesible · 1.8 asistente de primer uso · 1.9 inicio · 1.10 clientes · 1.11 catálogo · 1.12 formulario con totales en vivo y autoguardado · 1.13 emitir + vista de solo lectura · 1.14 lista con filtros · 1.17 PDF etiquetado (Typst + Liberation Sans, comando `export_pdf`) · 1.18 .docx integrado (`src/lib/export/docx.ts`, paquete `docx` MIT, títulos reales, fila de cabecera, es-ES; botón «Guardar Word» + comando `export_docx`) · 1.20 Ajustes (tus datos, impuestos/IRPF/ISP, plazo y pie, tamaño de texto 100/125/150 %, privacidad ampliada) · 1.21 PIN (`core::lock`: Argon2id, código de recuperación de 12 caracteres, espera de 30 s doblando tras 5 fallos; el backend rechaza todo con `locked` mientras está bloqueado; pantalla de bloqueo, bloqueo automático 0/1/5/15/30 min, «Bloquear ahora») · 1.19 carpeta de salida (propone «Mi unidad/opendocx» si hay Google Drive, si no Documentos/opendocx; aviso de que se sincroniza con Google; «Cambiar carpeta», «Abrir carpeta», volver a la propuesta; plugins dialog/opener usados solo desde Rust, sin permisos para la web) · 1.8b logotipo (se redibuja como PNG ≤600×300 en un canvas, almacén `core::blobs` por SHA-256 en `<datos>/blobs`, sale en PDF y .docx con texto alternativo) · 1.22 preguntas para el gestor (README + COMPLIANCE §7, 6 preguntas)

## En curso
- Revisión fase 1 (`docs/REVIEW-phase1.md`: 0 BLOCKER, 2 HIGH, 6 MEDIUM, 13 LOW). `.deb` de release compila
- Corregido: H2 (`recursive_triggers`), M1 (PIN actual para cambiar/quitar), M2, M3, M4 (pie congelado, migración `002_footer.sql`)
- Fusionado en main: 2.1 estilo, 2.8 cobros (fecha de pago, vencidas), 2.10 exportar datos (carpeta con data.json + blobs) y borrar datos de un cliente, 2.9 informe trimestral .xlsx
- Agente activo: 2.2/2.3/2.5 plantillas Word (rama `worktree-agent-ade69911ebaae8a7c`). Máx. 3 agentes a la vez (petición del usuario)
- Parados por el usuario, con commit wip en su rama: editor 4.1–4.6 (`worktree-agent-aa7ecd6329e48f77f`), hoja 5.1–5.3 (`worktree-agent-ad97d14784ae4899a`). Sync 3.1–3.5 y copia 3.6 no llegaron a guardar nada

## Siguiente paso exacto
1. H1 (número de partida de la serie), M5 (test de campos RD 1619 en el PDF), M6 (foco al confirmar borrado); casillas de COMPLIANCE del final de la revisión; prueba manual del `.deb`
2. Fusionar plantillas Word cuando acabe; retomar editor/hoja/sync/copia solo si el usuario lo pide
3. `✔ Fase 1 terminada` y cierre de fase 2 (revisión `architect`)

## Decisiones
- Diseño completo en `docs/PLAN.md` (talonario único para series fiscales, sync Noise sobre TCP, copia cifrada con age, PDF con Typst)
- **Firma (petición del usuario):** cada versión se instala encima de la anterior → APK siempre con el mismo keystore del usuario (fuera del repo), `versionCode` creciente, identificador fijo `es.opendocx.app`; tareas 3.15, 3.16, 5.8
- Para emitir una factura se exige nombre, NIF y dirección del cliente (lectura más segura del RD 1619/2012)
- El proyecto está en la raíz del repo git; `target/` del workspace Cargo también

- Rectificativa: una acción «Corregir o anular» crea un borrador con las líneas en negativo (rectificación por diferencias); para corregir solo una parte se editan las líneas antes de emitir

## Problemas abiertos
- Sin acceso a GitHub en esta sesión (token de `gh` inválido, sin remoto): el repo público `un1vers-tc/opendocx` no está creado; commits solo locales
- Sin SDK de Android ni Windows aquí: esos builds van por CI y los verifica el usuario; el keystore lo crea el usuario en su máquina
- Pendiente de la revisión: L5 hecho pero sin probar en Windows/Android; L13 (fijar acciones de CI por SHA)
- Iconos de la app: todavía los de la plantilla de Tauri (5.7)
- Los hooks del plugin simple-workflow bloquean en Bash descargas directas, borrados recursivos y lectura de la identidad de git; en Write, rutas absolutas del directorio personal
