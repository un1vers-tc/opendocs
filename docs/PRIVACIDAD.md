# Privacidad en opendocx

opendocx está hecho para que tus datos no salgan de tus dispositivos.

## Qué se guarda y dónde

| Dato | Dónde se guarda |
|---|---|
| Tus datos de autónomo (nombre, NIF, dirección, teléfono, correo, IBAN, logo) | Solo en tus dispositivos, en la carpeta de datos de la aplicación |
| Clientes (nombre, NIF, dirección) | Solo en tus dispositivos |
| Facturas, presupuestos, albaranes y su estado de pago | Solo en tus dispositivos |
| Los PDF y .docx que exportas, y los documentos del editor | En la carpeta que tú elijas |
| Tema claro u oscuro y otras preferencias | Solo en el dispositivo |

Si eliges una carpeta que otro servicio sincroniza (Google Drive, OneDrive…), ese servicio
recibe una copia de los archivos que guardes en ella. En el ordenador, si tienes Google Drive
instalado, opendocx propone su carpeta «Mi unidad/opendocx» y lo avisa en Ajustes; puedes
cambiarla por otra (por defecto, Documentos/opendocx). Tu base de datos nunca va a esa carpeta.

Carpeta de datos de la aplicación:

- Windows: `%APPDATA%\es.opendocx.app`
- Linux: `~/.local/share/es.opendocx.app`
- Android: almacenamiento privado de la aplicación

En Android, la copia automática de Google (Auto Backup) y el traspaso a un móvil nuevo están
desactivados: tus datos no se suben a Google Drive. Para llevarlos a otro móvil, usa «Copia de
seguridad» (cifrada) o vincúlalo con el PC.

Permisos en Android: **Internet** (solo para sincronizar por tu wifi) y **cámara** (solo para leer
el código QR al vincular el móvil; la imagen no se guarda ni se envía, y puedes pegar el texto en
su lugar).

**Fotos en los documentos.** Al insertar una imagen, abrir un Word y exportar (PDF, Word,
página web), opendocx quita los datos ocultos de la foto: posición GPS, cámara, fecha,
comentarios (EXIF, XMP, IPTC). Solo deja la orientación, para que la foto no salga girada.

**Copias automáticas de los documentos.** Mientras escribes, opendocx guarda copias del
documento en la carpeta de datos de la aplicación (como mucho una cada 5 minutos, las 10
últimas). Se borran solas 90 días después de la última copia.

## Qué no hace opendocx

- No recoge datos de uso, no tiene analíticas ni publicidad.
- No tiene cuentas de usuario ni servidores propios.
- No envía nada a la Agencia Tributaria.
- No envía nada a terceros, salvo al servicio de IA que tú actives y solo con tu permiso.
- No busca actualizaciones por Internet.

## Cuándo se usa la red

1. **Sincronización entre tu móvil y tu PC**: solo por tu wifi local, cifrada, y solo entre
   dispositivos que tú hayas vinculado. Puedes desvincularlos cuando quieras.
   - Mientras haya un dispositivo vinculado, el PC escucha en tu red local (puerto 47615) y
     responde a los avisos de búsqueda de tus dispositivos. Quien no esté vinculado no puede
     leer ni cambiar nada; como mucho puede hacer que la sincronización tarde un poco más.
   - Las claves que identifican cada dispositivo se guardan junto a la base de datos, en tu
     dispositivo, y no salen de él.
   - **Copias de seguridad:** van cifradas con la contraseña que eliges. Si la olvidas, nadie
     (tampoco opendocx) puede abrir la copia: se pierde.
2. **Funciones de IA** (opcionales, cuando estén disponibles): solo si las activas tú. Antes de
   enviar cualquier texto a un servicio externo, opendocx te avisa y te pide permiso. La clave de
   la API se guarda solo en tu dispositivo.

Fuera de esos dos casos, opendocx no se conecta a Internet.

## Límites que debes conocer

- **La base de datos no está cifrada dentro del dispositivo.** Está protegida por tu usuario del
  sistema (o por el almacenamiento privado de Android). Protege el dispositivo con contraseña o
  bloqueo de pantalla. Las copias de seguridad y la sincronización sí van cifradas.
- **opendocx no puede borrar a distancia los datos de un móvil perdido.** Puedes desvincularlo
  para que deje de sincronizar, pero lo que ya tenía guardado sigue en él. Usa el bloqueo de
  pantalla del móvil.
- **El PIN de opendocx bloquea la aplicación, no cifra los datos.** Sirve para que nadie la abra
  con el dispositivo en la mano. El PIN y el código de recuperación se guardan solo como huella
  Argon2id, nunca tal cual. Si pierdes los dos, no podrás abrir opendocx en ese dispositivo.
- **Alguien de tu misma wifi puede retrasar la sincronización**, pero no leerla ni cambiarla: puede
  ver que hay un opendocx en la red, contestar en lugar de tu PC o hacer que el PC pause las
  conexiones un minuto. opendocx prueba entonces las otras direcciones conocidas del PC y vuelve a
  intentarlo más tarde; sin tu vinculación nadie puede abrir una sesión.
- Los PDF y .docx que exportas o compartes ya no dependen de opendocx: quien los reciba los tiene.

## Tus derechos sobre los datos

Los datos son tuyos y están en tus dispositivos. Ya puedes:

- **Exportar todos tus datos** (portabilidad): en Ajustes → Privacidad, «Exportar todos mis datos»
  crea, en la carpeta que elijas, una carpeta con un archivo `data.json` (tus datos, ajustes,
  clientes, trabajos habituales y documentos), tu logotipo y tus plantillas de Word. No va cifrado: guárdalo en un sitio
  seguro. Si eliges una carpeta de Google Drive, opendocx te avisa antes de que se suba a Google.
- **Borrar los datos personales de un cliente** (derecho de supresión): en la ficha del cliente,
  «Borrar cliente». Sus datos se borran del todo (también de la base de datos en disco y de las
  copias automáticas que opendocx hace antes de actualizarse), y también en borradores,
  presupuestos y albaranes. Las facturas ya emitidas, y las rectificativas a medio hacer
  (que copian la factura que corrigen), se conservan, porque la ley obliga a guardarlas durante un plazo: lo habitual son 4 años a
  efectos fiscales (Ley General Tributaria, art. 66) y 6 años si te aplica el Código de Comercio
  (art. 30). Confírmalo con tu gestor. Las copias de seguridad antiguas y los PDF ya exportados
  siguen teniendo los datos.

Cuando esté disponible podrás además:

- **Hacer copias de seguridad cifradas** con una contraseña que solo conoces tú.

Si guardas datos de tus clientes, tú eres el responsable de esos datos. opendocx te ayuda a
protegerlos, pero no sustituye al asesoramiento de un profesional.

## Estado actual

Esta versión es la base de la aplicación: todavía no guarda facturas ni clientes. Este aviso se
actualiza en cada fase del desarrollo.
