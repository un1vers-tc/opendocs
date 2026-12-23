# PROGRESO — opendocx

**Fase actual:** Fases 0–5 hechas y revisadas; en curso, mejoras tras repasar todo el proyecto · **Fable calls: 1/5** (la 1, en el plan)

## Roles
- `docs/SPEC.md` §2: `architect` (plan y revisiones), `expert` (lo difícil), `fable-advisor` solo ante `DOUBT:` (máx. 1 por fase). Como mucho 3 agentes a la vez

## Hecho (detalle en `docs/REVIEW-phaseN.md` y en git)
- **0** base, licencias, CI · **1** facturas: numeración, emisión, rectificativas, PDF/Word, PIN · **2** plantillas de Word, cobros, informe trimestral, RGPD
- **3** móvil y sincronización cifrada, talonario, copia de seguridad, proyecto Android · **4** editor de documentos · **5** hoja, .xlsx/CSV, IA opcional, `release.yml`, licencias en la app, plantillas asistidas, README
- **Mejoras (diciembre):**
  - «Enviar» y «Abrir» los archivos guardados (`src-tauri/src/saved.rs`, `SharePlugin.kt`, `SavedFile.svelte`): en Android la carpeta de salida es privada y antes el PDF no se podía sacar
  - Vista de factura: importe, estado y botón principal arriba; el resto en «Guardar en otro formato» y «Más opciones». Inicio y pestañas más cortos en el móvil
  - Un presupuesto o albarán dice en qué factura se convirtió (`invoiced_in`) y pregunta antes de facturarlo otra vez
  - Hoja: copiar, cortar y pegar (también con Excel; las fórmulas se desplazan) y «Copias automáticas…»
  - Móvil: la cinta del editor es una fila que se desliza y se queda arriba; herramientas de la hoja compactas (texto y cuadrícula en la primera pantalla)
  - **Hoja en modo fácil** (por defecto; `src/features/hoja/easy.ts`, acciones en Rust `core::sheet`): sin casillas ni fórmulas, listas preparadas, «Añadir línea», «Quitar línea», «Sumar»; «Ver como Excel» en «Más opciones». Una lista pasa a presupuesto, albarán o factura (`core::lists`)
  - Varios albaranes en una factura y dinero en el inicio (`core::billing`; `source_id` guarda varios ids separados por espacio); mensajes para WhatsApp o correo (`core::messages`); «Guardar en Excel» (`export::document_xlsx`)
  - **Diseño 0.2.x:** hojas blancas sobre fondo teñido, Figtree, iconos Lucide, siete colores (`src/lib/ui/colors.css`, `color.svelte.ts`), inicio con «Últimos documentos», Ajustes por temas, avisos nuevos. Vídeos promocional y tutorial hechos fuera del repo
  - Windows: `windows.yml`, instalador en español, `src/lib/ui/drops.ts`
  - Icono propio (`src-tauri/icons/source`; se regenera con `pnpm tauri icon src-tauri/icons/source/icons.json`)

## Siguiente paso exacto
1. Probar en aparatos reales el APK 0.2.1 (`versionCode` 2001) y el `-setup.exe` 0.2.1, hechos aquí y entregados al usuario; mirar en Actions el resultado de `windows.yml`
2. Usuario: `docs/PRUEBAS-DISPOSITIVO.md` en sus aparatos (sobre todo «Enviar la factura desde el móvil»), guardar su keystore, ponerlo en los secretos de `android-release`, y etiqueta `v0.2.1` (README «Publicar una versión»)
3. AppImage: `scripts/appimage-runtime.json` está vacío (la versión sale sin AppImage). El usuario lanza en Actions → «Fill the AppImage runtime pin» → «Run workflow» (rama `main`); deja el resultado en `pin/appimage-runtime`, que se revisa y se fusiona

## Decisiones
- Talonario único para las series fiscales; sync Noise sobre TCP; copia cifrada con age; PDF con Typst (`docs/PLAN.md`)
- Cada versión se instala encima de la anterior: mismo keystore del usuario (fuera del repo), `versionCode` creciente, identificador `es.opendocx.app`
- Para emitir una factura se exige nombre, NIF y dirección del cliente (lectura más segura del RD 1619/2012); rectificativas por diferencias
- QR con jsQR en vez del plugin oficial (ML Kit no es libre). AppImage se mantiene: está en los objetivos del usuario

## Problemas abiertos
- Ramas `wip/editor`, `wip/fase4` y `wip/hoja` ya están en `main`: desde aquí no se pueden borrar (403), las borra el usuario
- `gh` no funciona aquí: solo `git push`; las Actions las mira el usuario. El APK se compila aquí instalando el SDK (`dl.google.com` permitido; Maven Central falla a ratos: usar el espejo de Google con un init script de Gradle); el instalador de Windows, por CI o aquí con mingw en una copia aparte y `crate-type = ["rlib"]` (con `cdylib` el enlazador falla: demasiados símbolos)
- 1025 Vitest y todas las de Rust pasan; copiar/pegar, «Abrir» y la cinta, probados en la app real de Linux. Sin probar en un aparato: compartir, cámara, certificados de la IA en Android, lectores de pantalla
- Menores: L10 de REVIEW-phase1 (bytes de .docx como JSON), L12/L13 de REVIEW-phase3, imágenes EMF al importar .docx
- Los hooks bloquean en Bash descargas directas, borrados recursivos y la identidad de git
