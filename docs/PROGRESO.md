# PROGRESO — opendocx

**Fase actual:** 3 (en curso) · Fases 0, 1 y 2 terminadas y revisadas · **Fable calls: 1/5** (1 = plan, Fase 0)

## Roles
- Roles de las primeras instrucciones (`docs/SPEC.md` §2, petición del usuario): `architect` (opus) plan + revisión de cada fase; `expert` (opus) para lo difícil; sesión principal con `/model sonnet`
- `fable-advisor` solo como último recurso ante líneas `DOUBT:` (máx. 1 por fase, 5 en total; la 1 se gastó en el plan)

## Hecho
- **Fase 0:** base Tauri v2 + Svelte 5 + Vite + TS, workspace Cargo `crates/{core,sync,export}`, shell (pestañas, tema morado claro/oscuro, avisos aria-live), CSP y permisos mínimos, licencias (`pnpm licenses:check`), CI (check, tests, fmt, clippy, licencias), README, PRIVACIDAD, ACCESIBILIDAD
- **Revisión Fase 0** (`docs/REVIEW-phase0.md`: 0 BLOCKER, 0 HIGH): corregidos M1, M3–M8 y L1–L4, L6, L7, L9–L12, L14; M2 a medias (LICENSE y lista de terceros van en el instalador + copyright en «Acerca de»; textos completos = tarea 5.8b)
- **Fase 1 (núcleo):** 1.1 `core::money` + `src/lib/money.ts` (vectores comunes en `tests/fixtures/money.json`) · 1.2 `core::validate` + `src/lib/validate.ts` (NIF/NIE/CIF, IBAN) · 1.3 `core::{db,error,hlc}` + `migrations/001_init.sql` · 1.4–1.5 numeración, emisión, rectificativas, inmutabilidad · 1.6 comandos Tauri + API tipada + errores en español · 1.7 kit de UI accesible · 1.8 asistente de primer uso · 1.9 inicio · 1.10 clientes · 1.11 catálogo · 1.12 formulario con totales en vivo y autoguardado · 1.13 emitir + vista de solo lectura · 1.14 lista con filtros · 1.17 PDF etiquetado (Typst + Liberation Sans, comando `export_pdf`) · 1.18 .docx integrado (`src/lib/export/docx.ts`, paquete `docx` MIT, títulos reales, fila de cabecera, es-ES; botón «Guardar Word» + comando `export_docx`) · 1.20 Ajustes (tus datos, impuestos/IRPF/ISP, plazo y pie, tamaño de texto 100/125/150 %, privacidad ampliada) · 1.21 PIN (`core::lock`: Argon2id, código de recuperación de 12 caracteres, espera de 30 s doblando tras 5 fallos; el backend rechaza todo con `locked` mientras está bloqueado; pantalla de bloqueo, bloqueo automático 0/1/5/15/30 min, «Bloquear ahora») · 1.19 carpeta de salida (propone «Mi unidad/opendocx» si hay Google Drive, si no Documentos/opendocx; aviso de que se sincroniza con Google; «Cambiar carpeta», «Abrir carpeta», volver a la propuesta; plugins dialog/opener usados solo desde Rust, sin permisos para la web) · 1.8b logotipo (se redibuja como PNG ≤600×300 en un canvas, almacén `core::blobs` por SHA-256 en `<datos>/blobs`, sale en PDF y .docx con texto alternativo) · 1.22 preguntas para el gestor (README + COMPLIANCE §7, 6 preguntas)

## En curso
- **Fase 1 terminada.** Prueba del `.deb` (Xvfb + tauri-driver, datos inventados): asistente → cliente → factura → emitir `2026-001` → PDF y Word con 193,75 / 40,69 / −29,06 / 205,38 € ✔; arreglo de la carpeta sin XDG confirmado en el `.deb` nuevo; los datos siguen tras reiniciar. LOW hechos después: L2 (cada dato que falta lleva a su campo, «Editar cliente» en el formulario, la comprobación usa los datos actuales del cliente), L11 (carpeta y aviso de Drive en el asistente), L13 (`THIRD_PARTY_NOTICES.txt` en los instaladores). L4 de la Fase 1 hecho (la vista dice «Corregida con R-…» y avisa al rectificar otra vez). Queda L10
- **Fase 2 terminada** (2.1, 2.2/2.3/2.5, 2.8, 2.9, 2.10). `docs/REVIEW-phase2.md`: 0 BLOCKER; corregidos H1 (plantilla sin datos obligatorios → no se ofrece y dice qué falta; migración 003 guarda las etiquetas), H2 (borrar cliente = borrado RGPD completo), M1 (plantillas con contenido externo o activo rechazadas), M2 (`{tipo}` obligatorio), M3 (`secure_delete`, WAL y copias previas a migraciones limpias), M4 (exportar datos: eliges carpeta, aviso si es Google Drive), M5, M6, L4, L9. Pruebas con LibreOffice 24.2 sin interfaz: plantilla de ejemplo rellenada → PDF con 241,25 / 50,66 / −36,19 / 255,72 €; el .dotx se abre (tipo de plantilla); el informe trimestral se abre en Calc con números y fechas reales. Después también L1, L2 (límite de 100 MiB y 2000 partes, etiquetas `{@…}` rechazadas), L3 (fecha de cobro no futura), L5–L8, L11–L13. Fase 2: solo queda L14 (texto del plan)
- **Fase 3:** 3.6 copia cifrada hecha y fusionada (`crates/sync/src/backup.rs`: age + scrypt 2^16; exportar, restaurar, fusionar; el dispositivo restaurado recibe una etiqueta de serie nueva con `settings::register_device`; 5 pruebas). 3.1–3.5 sincronización hecha y fusionada (`crates/sync`: identidad, código de vinculación + QR, Noise XXpsk3/KKpsk2, cambios y reglas de fusión, traspaso y recuperación del talonario; 14 pruebas por loopback). No se emite una factura mientras haya un conflicto de sincronización sin leer. 3.11 hecha: tarjeta «Copia de seguridad» en Ajustes (contraseña ≥10 con aviso de que no se recupera, guardar en Documentos, aviso tras 30 días; Elegir copia → Comprobar → Fusionar o Restaurar escribiendo RESTAURAR; tras restaurar avisa de que no tiene el talonario). Falta en el núcleo la opción «No he emitido ninguna factura después de esta copia» (PLAN §5). En móvil «Guardar copia» aún da `not_supported` (llega con 3.13). 3.9 hecha: en pantallas estrechas (o texto grande) las tablas pasan a tarjetas con el nombre de cada dato, botones de acción a lo ancho en una columna, cabecera compacta; nada se sale a 360 px (comprobado con capturas). Sin barra de acciones fija para no tapar el foco
- Parados por el usuario, con commit wip en su rama: editor 4.1–4.6 (`worktree-agent-aa7ecd6329e48f77f`), hoja 5.1–5.3 (`worktree-agent-ad97d14784ae4899a`). Sync 3.1–3.5 y copia 3.6 sin guardar nada

## Siguiente paso exacto
1. Fase 3: fusionar la rama del `expert` (3.8 + comandos de sync), luego pantallas 3.7/3.10 (vincular, talonario); luego 3.12–3.16 (Android, firma, CI) y revisión. Retomar editor/hoja solo si el usuario lo pide
2. LOW pendientes de REVIEW-phase2 cuando haya hueco

## Decisiones
- 2.4 (mapeo asistido), 2.6 (`.opendocx.json`) y 2.7 (PDF de plantillas importadas) pasan a 5.11–5.13: las plantillas con etiquetas y el PDF integrado ya cubren la necesidad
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
