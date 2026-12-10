# Privacidad en opendocx

opendocx está hecho para que tus datos no salgan de tus dispositivos.

## Qué se guarda y dónde

| Dato | Dónde se guarda |
|---|---|
| Tus datos de autónomo (nombre, NIF, dirección, teléfono, correo, IBAN, logo) | Solo en tu dispositivo, en la carpeta de datos de la aplicación |
| Clientes (nombre, NIF, dirección) | Solo en tu dispositivo |
| Facturas, presupuestos, albaranes y su estado de pago | Solo en tu dispositivo |
| Documentos y hojas de cálculo del editor | En la carpeta que tú elijas |
| Tema claro u oscuro y otras preferencias | Solo en tu dispositivo |

Carpeta de datos de la aplicación:

- Windows: `%APPDATA%\es.opendocx.app`
- Linux: `~/.local/share/es.opendocx.app`
- Android: almacenamiento privado de la aplicación

## Qué no hace opendocx

- No recoge datos de uso, no tiene analíticas ni publicidad.
- No tiene cuentas de usuario ni servidores en la nube.
- No envía nada a la Agencia Tributaria ni a ningún tercero.

## Cuándo se usa la red

1. **Sincronización entre tu móvil y tu PC** (cuando esté disponible): solo por tu wifi local,
   cifrada, y solo entre dispositivos que tú hayas vinculado. Puedes desvincularlos cuando quieras.
2. **Funciones de IA** (opcionales, cuando estén disponibles): solo si las activas tú. Antes de
   enviar cualquier texto a un servicio externo, opendocx te avisa y te pide permiso. La clave de
   la API se guarda solo en tu dispositivo.

Fuera de esos dos casos, opendocx no se conecta a Internet.

## Tus derechos sobre los datos

Los datos son tuyos y están en tu dispositivo. Cuando estas funciones estén disponibles podrás:

- **Exportar todos tus datos** (portabilidad).
- **Borrar los datos personales de un cliente** (derecho de supresión). Las facturas ya emitidas
  se conservan, porque la ley obliga a guardarlas durante un plazo (consulta con tu gestor cuál
  te corresponde; lo habitual son 4 años a efectos fiscales y 6 años para los libros y
  justificantes de la actividad).
- **Hacer copias de seguridad cifradas** con una contraseña que solo conoces tú.

Si guardas datos de tus clientes, tú eres el responsable de esos datos. opendocx te ayuda a
protegerlos, pero no sustituye al asesoramiento de un profesional.

## Estado actual

Esta versión es la base de la aplicación: todavía no guarda facturas ni clientes. Este aviso se
actualiza en cada fase del desarrollo.
