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

En desarrollo. Ahora mismo existe la base de la aplicación: las tres secciones, el tema claro y
oscuro y los ajustes. Las fases y su avance están en [`docs/PLAN.md`](docs/PLAN.md) y
[`docs/PROGRESO.md`](docs/PROGRESO.md).

## Capturas

Se añadirán cuando existan las pantallas de facturas.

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

1. Instala JDK 17, el SDK de Android (plataforma 34 y *build-tools*) y el NDK.
2. Define `ANDROID_HOME` y `NDK_HOME`.

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
```

```bash
pnpm tauri android init
```

```bash
pnpm tauri android build --apk
```

Firma el APK con tu propio almacén de claves (nunca lo subas al repositorio).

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
están en [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) y sus textos y avisos completos en
[`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt); los instaladores incluyen los tres archivos.

Word y Excel son marcas de Microsoft. opendocx no está afiliado a Microsoft.
