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
- **Pausa por límite de uso (copia de seguridad pedida por el usuario).** Revisión fase 1 hecha (`docs/REVIEW-phase1.md`: 0 BLOCKER, 2 HIGH, 6 MEDIUM, 13 LOW). `.deb` de release compila (categoría corregida a Productivity)
- Corregido: H2 (`recursive_triggers`), M2 (rectificativa no anterior al original), M3 (factura sin total negativo)
- M1 a medias: núcleo + comandos `set_pin(current?, pin)` / `remove_pin(current)` devuelven `PinChange` y piden el PIN actual (tests OK). **Falta** el frontend: `src/lib/api/lock.ts`, campo «PIN actual» en `LockSettings.svelte`, `es.fields.current_pin`, `Ajustes.test.ts`
- 8 agentes en ramas `worktree-agent-*` (`git branch`), parados con commit wip: 2.2/2.3/2.5 plantillas Word, 2.9 xlsx, 2.1 estilo, 2.8+2.10 cobros/RGPD, 3.1–3.5 sync, 3.6 copia age, 4.1–4.6 editor, 5.1–5.3 hoja

## Siguiente paso exacto
1. Terminar M1 (frontend), luego H1 (número de partida de la serie), M4 (pie congelado, migración 002), M5, M6; aplicar casillas de COMPLIANCE del final de la revisión; prueba manual del `.deb`
2. Revisar cada rama de agente (`git log main..<rama>`), terminar lo que falte (máx. 3 agentes a la vez, petición del usuario) y fusionar en main; renumerar migraciones si chocan
3. `✔ Fase 1 terminada` y seguir con fase 2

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
