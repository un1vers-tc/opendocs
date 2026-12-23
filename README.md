# opendocx

Aplicación libre con dos partes:

1. **Facturas y albaranes:** crea plantillas de facturas, presupuestos, albaranes y facturas
   rectificativas para un autónomo, y las guarda en Word (.docx, .dotx) y PDF.
2. **Word y Excel:** un editor de documentos y una hoja de cálculo sencillos.

Está pensada para **Android**, **Windows** y **Linux** (Ubuntu y Debian) con el mismo código; hoy
solo se ha probado en Linux. Toda la interfaz está en español.

> **Aviso:** opendocx genera plantillas. Consulta con tu gestor su uso para facturar.
>
> Tú revisas y emites cada documento y eres responsable de lo que emites. opendocx no envía nada
> a la Agencia Tributaria.

## Preguntas para tu gestor

opendocx no sustituye a tu gestor. Antes de usarlo para facturar, pregúntale:

1. Si guardar las facturas en opendocx lo convierte en un «sistema informático de facturación»
   según el Real Decreto 1007/2023 cuando esa obligación empiece para los autónomos, y qué
   deberías usar entonces.
2. Si te valen la serie nueva que se abre al recuperar la numeración de un dispositivo perdido
   (por ejemplo `B-2026-001`) y la numeración de presupuestos y albaranes por dispositivo.
3. Qué retención de IRPF te corresponde y cuándo aplicar la inversión del sujeto pasivo o el
   IVA del 10 %.
4. Si te vale rectificar las facturas «por diferencias» (una rectificativa con los importes en
   negativo).
5. Cuánto tiempo debes conservar las facturas y qué hacer cuando pase ese plazo.
6. Si siempre necesitas factura completa con nombre, NIF y dirección del cliente (opendocx los
   pide para emitir) o si a veces te vale una factura simplificada.

## Estado

Todas las fases del plan están hechas y revisadas; falta probarla en móviles y ordenadores
reales ([`docs/PRUEBAS-DISPOSITIVO.md`](docs/PRUEBAS-DISPOSITIVO.md)). Qué hace hoy:

- **Facturas y albaranes:** facturas, presupuestos, albaranes y rectificativas con numeración
  correlativa por serie (`2026-001`, `R-2026-001`); una factura emitida no se puede editar ni
  borrar, solo rectificar. IVA 21 % / 10 % / inversión del sujeto pasivo e IRPF configurable.
  PDF y Word con tus datos y tu logotipo, o con tu propia plantilla de Word (se prepara paso a
  paso); en el móvil, el PDF se envía por WhatsApp o correo con un toque. Clientes, trabajos y precios, cobros e informe trimestral.
- **Para cobrar:** el inicio dice cuánto te deben y cuánto has facturado en el trimestre; mensajes ya
  escritos para enviar un documento o recordar un pago por WhatsApp o correo; varios albaranes en una
  sola factura; y cualquier documento también en Excel, con sus cuentas.
- **Móvil y ordenador:** se vinculan con un código QR y se sincronizan por la red de casa, cifrado
  y sin servidores. Solo el dispositivo que tiene el «talonario» numera facturas, así no se repite
  ningún número.
- **Word y Excel:** documentos con formato, encabezado y pie, «Página X de Y», corrector de español
  y plantilla «Trabajo de clase»; hoja de cálculo con un modo fácil sin fórmulas
  (listas preparadas, «Añadir línea», «Sumar») y otro como Excel (SUMA, PROMEDIO); una lista se
  convierte en presupuesto, albarán o factura.
  Abre y guarda Word (.docx, .dotx), Excel (.xlsx), CSV, PDF, HTML, texto y Markdown.
- **A tu gusto:** siete colores, tema claro u oscuro y tres tamaños de letra.
- **Seguridad:** PIN, copia de seguridad cifrada, exportar todos tus datos y borrar los de un
  cliente. Ayuda de IA opcional («Corregir», «Resumir») con tu propia clave, apagada por defecto.

Las fases y su avance están en [`docs/PLAN.md`](docs/PLAN.md) y
[`docs/PROGRESO.md`](docs/PROGRESO.md).

## Capturas

Con datos inventados.

![Inicio de «Facturas y albaranes» con el botón «Nueva factura», lo que te deben y los últimos documentos](docs/capturas/facturas.png)

![En el móvil: inicio, una factura con «Enviar PDF», el tema oscuro y la aplicación en verde](docs/capturas/movil.png)

![Formulario de una factura nueva: cliente, fechas, trabajos y los totales al lado](docs/capturas/nueva-factura.png)

![«Word y Excel»: nuevo documento, trabajo de clase, nueva hoja de cálculo y recientes](docs/capturas/word-y-excel.png)

![Hoja de cálculo en modo fácil: lista de material de obra con «Añadir línea», «Quitar línea», «Sumar» y el total](docs/capturas/hoja.png)

## Instalar y actualizar

Descarga el instalador de la página «Releases» del repositorio:

- **Ubuntu / Debian:** el `.deb` (doble clic o `sudo apt install ./opendocx_….deb`). También hay
  un AppImage que no necesita instalarse.
- **Windows:** el `-setup.exe`. Se instala solo para tu usuario, sin pedir permisos de
  administrador. El instalador no lleva firma de pago: si Windows avisa con «Windows protegió su
  PC», pulsa «Más información» → «Ejecutar de todas formas».
- **Android:** el `.apk`. El móvil te pedirá permiso para instalar apps de esta fuente.

**Para actualizar**, instala la versión nueva encima de la que tienes: tus facturas, clientes y
documentos se conservan. Antes, por si acaso, haz una copia en Ajustes → Copia de seguridad.
opendocx no se actualiza solo ni se conecta a internet para buscar versiones.

## Privacidad y accesibilidad

- Tus datos se guardan solo en tus dispositivos. Sin cuentas, sin analíticas, sin publicidad y
  sin servidores de opendocx: [`docs/PRIVACIDAD.md`](docs/PRIVACIDAD.md).
- Objetivo de accesibilidad WCAG 2.2 AA: [`docs/ACCESIBILIDAD.md`](docs/ACCESIBILIDAD.md).

## Compilar

Hace falta [Node.js 22](https://nodejs.org), [pnpm](https://pnpm.io) y
[Rust](https://rustup.rs) en los tres sistemas.

### Ubuntu 22.04 / 24.04 y Debian 12

```bash
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

```bash
pnpm install
```

```bash
pnpm tauri dev
```

Para crear los instaladores (`.deb` y AppImage):

```bash
pnpm tauri build --bundles deb,appimage
```

El AppImage lleva dentro bibliotecas del sistema (GTK, WebKitGTK…, muchas LGPL o GPL). Si lo
compartes, comparte también sus licencias y su código fuente: el flujo «Release» los prepara
(`scripts/appimage-licenses.mjs`).

### Windows 10 / 11

1. Instala las *Build Tools* de Visual Studio con «Desarrollo para el escritorio con C++».
2. Instala Rust con `rustup` (toolchain `msvc`), Node.js 22 y pnpm. WebView2 ya viene con
   Windows 11.

```bash
pnpm install
```

```bash
pnpm tauri build --bundles nsis
```

El instalador queda en `target/release/bundle/nsis/`. No está firmado: Windows mostrará
«Más información → Ejecutar de todos modos».

### Android

1. Instala JDK 17 o posterior, el SDK de Android (con *build-tools*) y el NDK.
2. Define `ANDROID_HOME` y `NDK_HOME`.

```bash
rustup target add aarch64-linux-android
```

El proyecto Android ya está en `src-tauri/gen/android` (no hace falta `tauri android init`;
detalles en [`docs/ANDROID.md`](docs/ANDROID.md)).

```bash
pnpm tauri android build --apk --target aarch64
```

El APK sin firmar queda en `src-tauri/gen/android/app/build/outputs/apk/universal/release/`.
Funciona **solo en móviles de 64 bits** (arm64); no se instala en móviles de 32 bits.

#### Firmar el APK (siempre con la misma clave)

Android solo instala una versión nueva encima de la anterior, sin perder los datos, si las dos
están firmadas con **la misma clave**. Si pierdes la clave no podrás actualizar: tendrías que
desinstalar (se borran los datos del móvil) y volver a instalar.

1. Crea la clave **una sola vez**, fuera de la carpeta del proyecto:

   ```bash
   mkdir -p ~/claves-opendocx
   keytool -genkeypair -v -keystore ~/claves-opendocx/opendocx-release.jks -alias opendocx -keyalg RSA -keysize 4096 -validity 10000
   ```

2. Guarda una copia del archivo `.jks` y de su contraseña en dos sitios seguros (por ejemplo, un
   pendrive en casa y un gestor de contraseñas). Nunca lo subas al repositorio.
3. Crea `keystore.properties` en la raíz del proyecto (Git lo ignora). Si no escribes la
   contraseña, el script te la pide:

   ```
   storeFile=~/claves-opendocx/opendocx-release.jks
   keyAlias=opendocx
   ```

4. Firma con `scripts/sign-apk.sh`. La primera vez muestra una línea `certSha256=…`: añádela a
   `keystore.properties` y el script rechazará cualquier otra clave por error.
5. El APK firmado queda en `target/apk/opendocx_<versión>.apk`. Ábrelo en el móvil para
   instalarlo o usa `adb install -r`.

**Versión:** en cada versión nueva sube `version` en `src-tauri/tauri.conf.json`, `package.json` y
`Cargo.toml` (las tres iguales, formato X.Y.Z). Android usa
`versionCode = X × 1 000 000 + Y × 1 000 + Z`, que siempre crece si Y y Z son menores que 1000.
`node scripts/android-version.mjs` lo comprueba.

**GitHub Actions (opcional):** el flujo «Android» compila y comprueba el APK en cada cambio, **sin
firmar y sin acceso a la clave**. Solo lo firma el trabajo `sign`, y solo al publicar una versión
(flujo «Release», ver «Publicar una versión») o al lanzarlo a mano desde `main`, después de que tú
lo apruebes. Para activarlo, en Settings → Environments crea el entorno `android-release`:
1. Marca «Required reviewers» y ponte a ti como revisor.
2. En «Deployment branches and tags» elige «Selected branches and tags» y añade `main` y `v*`.
3. Añade como **secretos del entorno** (no del repositorio) `ANDROID_KEYSTORE_BASE64` (lo que
   muestra `base64 -w0 ~/claves-opendocx/opendocx-release.jks`), `ANDROID_KEYSTORE_PASSWORD`,
   `ANDROID_KEY_ALIAS` y `ANDROID_KEY_PASSWORD`, y la variable `ANDROID_CERT_SHA256` con el valor
   de `certSha256`. Si ya los tenías como secretos del repositorio, bórralos de allí.

El APK firmado con esa misma clave queda para descargar en la ejecución del flujo
(`opendocx_<versión>_android`).

Una versión de prueba (`pnpm tauri android dev`) lleva otra clave: desinstálala antes de instalar
la versión firmada.

### Publicar una versión (GitHub Actions)

El flujo «Release» (`.github/workflows/release.yml`) pasa las mismas pruebas que CI y, si van
bien, crea los cuatro instaladores (`.deb`, AppImage, `-setup.exe` de Windows y el APK firmado)
cuando subes una etiqueta `vX.Y.Z`. Junto al AppImage publica las licencias
(`….AppImage-licenses.txt`, también dentro del AppImage) y el código fuente exacto
(`….AppImage-sources.tar`) de las bibliotecas de Ubuntu que lleva:

1. Sube la versión en `src-tauri/tauri.conf.json`, `package.json` y `Cargo.toml` (las tres
   iguales y mayores que la última publicada) y haz commit en `main`.
2. Comprueba: `node scripts/release-check.mjs v0.2.0`.
3. Crea y sube la etiqueta: `git tag v0.2.0` y `git push origin v0.2.0`.
4. Cuando GitHub lo pida, aprueba el trabajo `sign` (entorno `android-release`).
5. En Releases queda un **borrador** con los cuatro instaladores, las licencias y el código
   fuente del AppImage y `SHA256SUMS.txt`. Revísalo y publícalo tú. No borres los dos archivos
   del AppImage: sin ellos no se puede repartir.

El arranque del AppImage (su «runtime», que lleva dentro libfuse, LGPL) está fijado en
`scripts/appimage-runtime.json`, con la suma SHA-256 del runtime y del código fuente exacto de
todo lo que lleva. Mientras falte un dato, la versión sale **sin AppImage** (el `.deb`, el
instalador de Windows y el APK sí salen): rellénalo una vez (lo explica el propio archivo y
`node scripts/appimage-licenses.mjs runtime-pin` dice qué falta) y cámbialo solo entero.

El flujo se para si la etiqueta no coincide con la versión, si no es mayor que la última etiqueta
`v…` (Android no instalaría la actualización), si la etiqueta no está en `main`, si cambia el
identificador `es.opendocx.app` o si alguien añade actualización automática por red.

**Secretos que necesita:** solo los del entorno `android-release` (ver arriba):
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`ANDROID_KEY_PASSWORD` y la variable `ANDROID_CERT_SHA256`. El borrador usa el `GITHUB_TOKEN`
automático. El instalador de Windows no se firma, así que no necesita más secretos.

Cada versión se instala encima de la anterior y conserva los datos: el identificador
(`es.opendocx.app`) y el paquete `opendocx` de Ubuntu/Debian no cambian, Windows instala siempre
para el usuario actual y el APK va firmado con la misma clave. opendocx nunca busca ni descarga
actualizaciones por su cuenta: para actualizar, descarga e instala la versión nueva.

## Pruebas

```bash
pnpm check
```

```bash
pnpm test
```

```bash
cargo test --workspace
```

```bash
pnpm licenses:check
```

## Licencia

[GPL-3.0-or-later](LICENSE). Software libre, sin garantía. Las licencias de las dependencias
están en [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md). Los textos y avisos completos de lo
que lleva la aplicación (programas, tipos de letra, diccionario y bibliotecas de Android) están en
[`src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt`](src-tauri/resources/licenses/THIRD_PARTY_NOTICES.txt),
que `pnpm licenses:check` genera y mantiene al día. Los instaladores y el APK lo llevan junto a
`LICENSE`, y la aplicación muestra los dos sin conexión en Ajustes → Acerca de («Ver licencia» y
«Ver licencias de terceros»).

Word y Excel son marcas de Microsoft. opendocx no está afiliado a Microsoft.
