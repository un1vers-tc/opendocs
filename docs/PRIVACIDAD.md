# Privacidad en opendocx

opendocx está hecho para que tus datos no salgan de tus dispositivos.

## Qué se guarda y dónde

| Dato | Dónde se guarda |
|---|---|
| Tus datos de autónomo (nombre, NIF, dirección, teléfono, correo, IBAN, logo) | Solo en tus dispositivos, en la carpeta de datos de la aplicación |
| Clientes (nombre, NIF, dirección) | Solo en tus dispositivos |
| Facturas, presupuestos, albaranes y su estado de pago | Solo en tus dispositivos |
| Lo que exportas (PDF, Word, Excel, CSV, archivos `.opendocx.json`), los documentos del editor y las hojas de cálculo | En la carpeta que tú elijas |
| Tema claro u oscuro y otras preferencias | Solo en el dispositivo |
| Ayuda de IA, si la activas: dirección del servicio, modelo, tu clave de la API y la fecha de tu permiso | Solo en el dispositivo: no se sincroniza, no se exporta y no va en las copias de seguridad |

En el móvil, los PDF y documentos que guardas quedan dentro de opendocx y las demás aplicaciones no
los ven. Solo salen si pulsas «Enviar» o «Abrir»: entonces la aplicación que elijas (WhatsApp, el
correo…) recibe una copia de ese archivo y se aplican sus condiciones.

«Enviar al cliente» y «Recordar el pago» escriben un mensaje con el número, la fecha y el total de la
factura y, si la has puesto, tu cuenta (IBAN). opendocx no lo manda: al pulsar «Abrir WhatsApp» o
«Abrir el correo» se abre ese programa con el texto y el teléfono o el correo del cliente, y tú
decides si lo envías. WhatsApp se abre con una dirección de internet (`wa.me`) que lleva el mensaje:
si no quieres que pase por ahí, usa «Copiar el mensaje».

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

Permisos en Android: **Internet** (solo para sincronizar por tu wifi y, si la activas, para la
ayuda de IA) y **cámara** (solo para leer
el código QR al vincular el móvil; la imagen no se guarda ni se envía, y puedes pegar el texto en
su lugar).

**Fotos en los documentos.** Al insertar una imagen, abrir un Word y exportar (PDF, Word,
página web), opendocx quita los datos ocultos de la foto: posición GPS, cámara, fecha,
comentarios (EXIF, XMP, IPTC). Solo deja la orientación, para que la foto no salga girada.

**Copias automáticas de los documentos y las hojas.** Mientras escribes, opendocx guarda copias
en la carpeta de datos de la aplicación (como mucho una cada 5 minutos, las 10 últimas). Se
borran solas 90 días después de la última copia.

**Archivos `.opendocx.json`.** Sirven para pasar un documento o una plantilla a otro opendocx. El
de una factura lleva los datos del cliente (nombre, NIF, dirección) y no va cifrado: trátalo como
el PDF de esa factura. Al abrirlo, opendocx no sobrescribe nada ni recupera un cliente que
borraste.

**PDF exacto con LibreOffice** (solo en el ordenador, si tienes LibreOffice instalado):
opendocx pasa el documento relleno a tu LibreOffice en una carpeta temporal de la aplicación y
la borra al terminar. Todo ocurre en tu ordenador.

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
2. **Ayuda de IA** (opcional y desactivada al instalar): en Ajustes → «Ayuda de IA» escribes la
   dirección de un servicio de IA que elijas tú, el modelo y tu propia clave. Antes de enviar nada,
   opendocx te dice a qué servidor irán los textos (por ejemplo `api.ejemplo.com`) y te pide
   permiso; lo guarda con su fecha. Si cambias la dirección a otro servidor, vuelve a pedírtelo.
   - **Qué se envía**: solo cuando pulsas «Corregir» o «Resumir» en el editor de «Word y Excel»,
     el texto que hayas seleccionado o, sin selección, el párrafo donde estás («Corregir») o todo el
     texto del documento («Resumir»), con el nombre del modelo y tu clave. No se envían el título,
     el encabezado ni el pie de página, ni nada de «Facturas y albaranes» (facturas, presupuestos,
     albaranes, clientes, tus datos de empresa).
   - **A quién**: solo al servidor de esa dirección, por una conexión cifrada (https). Solo se
     admite `http://` sin cifrar para un servidor de tu propio ordenador o de tu red local; en ese
     caso, otra persona de esa red podría leer el texto y la clave, así que úsalo solo en una red
     de confianza.
     opendocx no sigue redirecciones a otros servidores. Si tu red usa un proxy (por ejemplo, la de
     un centro educativo), la conexión pasa por él, cifrada.
   - **Qué hace ese servicio con el texto** depende de sus condiciones, no de opendocx: léelas
     antes. No envíes datos personales de otras personas.
   - **El resultado** se muestra antes como vista previa: el documento no cambia hasta que lo
     aceptas.
   - **La clave** se guarda solo en el dispositivo, junto a la base de datos: no se sincroniza, no
     se exporta, no va en las copias de seguridad y no se escribe en ningún registro.
   - **Retirar el permiso** («Retirar el permiso y borrar la clave», en el mismo apartado de
     Ajustes) apaga la ayuda y borra la clave del dispositivo, también de las copias internas que
     opendocx guarda antes de actualizarse.
   - El formato de la petición es el de «chat completions» compatible con OpenAI, que aceptan
     muchos servicios; opendocx no incluye programas de ningún servicio concreto.

Fuera de esos dos casos, opendocx no se conecta a Internet.

El instalador de Windows puede descargar de Microsoft el componente WebView2 si tu Windows no lo
tiene (Windows 11 ya lo trae). Eso lo hace el instalador, no opendocx.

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
- Los archivos que exportas o compartes (PDF, Word, Excel, CSV, `.opendocx.json`) ya no dependen de
  opendocx: quien los reciba los tiene.

## Tus derechos sobre los datos

Los datos son tuyos y están en tus dispositivos. Puedes:

- **Exportar todos tus datos** (portabilidad): en Ajustes → Privacidad, «Exportar todos mis datos»
  crea, en la carpeta que elijas, una carpeta con un archivo `data.json` (tus datos, ajustes,
  clientes, trabajos habituales y documentos), tu logotipo y tus plantillas de Word. No va cifrado: guárdalo en un sitio
  seguro. Si eliges una carpeta de Google Drive, opendocx te avisa antes de que se suba a Google.
  En el móvil es un solo archivo `.zip` que mandas o guardas con «Enviar».
- **Borrar los datos personales de un cliente** (derecho de supresión): en la ficha del cliente,
  «Borrar cliente». Sus datos se borran del todo (también de la base de datos en disco y de las
  copias automáticas que opendocx hace antes de actualizarse), y también en borradores,
  presupuestos y albaranes. Las facturas ya emitidas, y las rectificativas a medio hacer
  (que copian la factura que corrigen), se conservan, porque la ley obliga a guardarlas durante un plazo: lo habitual son 4 años a
  efectos fiscales (Ley General Tributaria, art. 66) y 6 años si te aplica el Código de Comercio
  (art. 30). Confírmalo con tu gestor. Las copias de seguridad antiguas y los PDF ya exportados
  siguen teniendo los datos, igual que los archivos `.opendocx.json` que hayas guardado.
- **Hacer copias de seguridad cifradas** con una contraseña que solo conoces tú (Ajustes →
  «Copia de seguridad»).
- **Retirar el permiso de la ayuda de IA** y borrar tu clave cuando quieras (Ajustes → «Ayuda de
  IA»).

Si guardas datos de tus clientes, tú eres el responsable de esos datos. opendocx te ayuda a
protegerlos, pero no sustituye al asesoramiento de un profesional.

## Estado de este aviso

Describe la versión actual de opendocx: facturas, presupuestos y albaranes, clientes,
sincronización por wifi, copias de seguridad, editor, hoja de cálculo y ayuda de IA opcional. Si
una versión nueva cambia qué datos se guardan o se envían, este aviso se actualiza con ella.
