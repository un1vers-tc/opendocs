# Pruebas en dispositivos reales

Comprobaciones a mano antes de usar opendocx de verdad y antes de cada versión nueva.
Usa solo **datos inventados** (cliente «Cliente de Prueba S.L.», NIF `B00000000`, importes cualquiera).

> **Importante.** Las facturas emitidas no se pueden borrar y gastan número (`2026-001`, `2026-002`…).
> Haz estas pruebas **antes** de empezar a facturar de verdad y, al terminar, borra los datos de prueba:
> - Móvil: desinstala opendocx (borra sus datos).
> - Linux: borra la carpeta `~/.local/share/es.opendocx.app`.
> - Windows: borra la carpeta `%APPDATA%\es.opendocx.app`.
>
> Una versión de depuración (debug) está firmada con otra clave: desinstálala antes de instalar la versión firmada.

## Qué necesitas
- El móvil Android y el ordenador (Linux o Windows) **en la misma wifi**.
- El APK firmado con tu clave (ver README, «Firma de la app»).
- Un bolígrafo para apuntar ✔ o ✖ en la tabla del final.

## 1. Instalación
1. Instala el APK en el móvil y el instalador en el ordenador.
2. Abre la app en los dos. Debe salir «Facturas y albaranes» con el botón «➕ Nueva factura» arriba.
3. Rellena tus datos de prueba en Ajustes (nombre, NIF inventado, dirección).

## 2. Vincular el móvil
1. Ordenador: Ajustes → Sincronización → «Vincular móvil». Sale un código QR.
2. Si Windows pregunta por el cortafuegos, marca **solo «Redes privadas»** y acepta.
3. Móvil: Ajustes → Sincronización → «Vincular con el ordenador» → «Escanear el código QR».
   Permite la cámara. (Si no la permites, copia el código del ordenador y pégalo: también debe funcionar.)
4. Ordenador: pregunta «¿Vincular «nombre del móvil»?» → «Sí».
5. ✔ si cada aparato sale en la lista de dispositivos del otro.

## 3. Sincronizar
1. Ordenador: crea el cliente de prueba.
2. Móvil: «Sincronizar ahora». ✔ si el cliente aparece en el móvil.
3. Móvil: crea un presupuesto en borrador. Ordenador: «Sincronizar ahora». ✔ si aparece.
4. Pon el móvil en modo avión y pulsa «Sincronizar ahora». ✔ si sale un aviso en palabras (sin códigos raros) y la app sigue funcionando.

## 4. Talonario (quién pone los números)
1. Al principio el ordenador tiene el talonario. En el móvil, crea una factura: en vez de «Emitir» sale la casilla «Lista para emitir». Márcala.
2. Sincroniza. En el ordenador, emite esa factura. ✔ si recibe el número siguiente (`2026-001`).
3. Móvil: «Traer el talonario». ✔ si la línea de la portada dice que lo tiene el móvil.
4. Emite otra factura en el móvil y sincroniza. ✔ si el número sigue la serie y **no se repite** en el ordenador.
5. Solo con datos de prueba: «Recuperar el talonario» (escribe RECUPERAR). ✔ si avisa de que empieza una serie nueva.

### Enviar la factura desde el móvil
1. Abre una factura emitida: arriba salen el importe y «Enviar PDF». Púlsalo.
   ✔ si aparece la pantalla de compartir de Android con WhatsApp, el correo, Drive…
2. Mándatela a ti. ✔ si llega el PDF y se abre bien.
3. Vuelve a opendocx y pulsa «Abrir». ✔ si se abre en tu lector de PDF.
4. En «Word y Excel», exporta un documento a Word y pulsa «Enviar». ✔ si llega el .docx.
5. Ajustes → «Exportar todos mis datos». ✔ si se crea un .zip y se puede enviar.

### Mensajes, albaranes y hoja fácil
1. En una factura sin cobrar pulsa «Recordar el pago» → «Abrir WhatsApp». ✔ si se abre WhatsApp con el
   texto escrito y el teléfono del cliente. Repite con «Abrir el correo».
2. Termina dos albaranes del mismo cliente. En el inicio pulsa «2 albaranes sin facturar…» → «Hacer factura».
   ✔ si la factura lleva las líneas de los dos y sus números en las notas.
3. «Word y Excel» → «Nueva hoja de cálculo» → «Material de obra». Rellena dos líneas pulsando Intro.
   ✔ si pasa sola de casilla en casilla (el teclado no se cierra) y el total cambia.
4. «Añadir línea», «Quitar línea», «Sumar» y «Deshacer». ✔ si el total siempre cuadra.
5. «Hacer presupuesto o factura» → «Presupuesto». ✔ si se abre un borrador con esas líneas.
6. En una factura, «Guardar en Excel». ✔ si se abre en Excel o LibreOffice y los importes coinciden con el PDF.

## 5. Copia de seguridad
1. Móvil: Ajustes → «Hacer copia de seguridad» → contraseña de 10 letras o más → «Guardar copia».
   ✔ si puedes compartirla o guardarla y la app dice dónde quedó.
2. Pasa el archivo al ordenador. Ordenador: «Recuperar una copia» → «Elegir copia» → contraseña → «Comprobar».
   ✔ si el resumen cuadra con lo que tenías. Prueba una contraseña mala: ✔ si lo dice claro.
3. «Fusionar». ✔ si no se pierde nada de lo que ya había en el ordenador.

## 6. Accesibilidad en el móvil
1. **TalkBack** (Ajustes de Android → Accesibilidad): recorre la portada, «Nueva factura» y el formulario.
   ✔ si cada botón y casilla dice su nombre y los errores se leen en voz alta.
2. **Letra grande**: Ajustes de Android → Pantalla → Tamaño de fuente al máximo (y tamaño de pantalla al máximo).
   ✔ si no hay texto cortado ni hay que mover la pantalla hacia los lados.
3. **Tema oscuro** del sistema. ✔ si todo se lee bien.
4. **Bloqueo con PIN**: actívalo, cierra la app del todo y ábrela. ✔ si pide el PIN.
5. **Barras del móvil**: mira la parte de arriba y la de abajo de cada pantalla, también con el móvil en horizontal.
   ✔ si las pestañas y los botones no quedan debajo de la barra de estado (hora, batería), de la cámara
   ni de la barra de navegación de abajo, y se pueden pulsar todos.
6. **Teclado**: en «Nueva factura», escribe en el último campo de la pantalla (por ejemplo, el importe de la
   última línea). ✔ si el teclado nunca tapa el campo en el que escribes ni el aviso de error.

## 7. Actualizar sin perder datos (versión N → N+1)
1. Con la versión N instalada y datos de prueba dentro, instala la versión N+1 **encima** (sin desinstalar).
2. ✔ si se instala y siguen todos los datos.
3. Si Android dice «App no instalada»: la firma no coincide. **No desinstales** (perderías los datos): haz antes una copia de seguridad y revisa la clave (README).
4. Repite en el ordenador: instala la versión nueva encima. ✔ si conserva los datos.

## 8. Privacidad
1. Ajustes de Android → Google → Copia de seguridad: ✔ si opendocx **no** se copia a Google Drive.
2. ✔ si la app funciona entera sin internet (modo avión), salvo sincronizar.
3. Solo si usas la ayuda de IA: en el móvil, con wifi, activa un servicio `https://` y pulsa «Corregir»
   en un documento de prueba. ✔ si llega el resultado (el móvil reconoce el certificado del servicio).

## 9. Lectores de pantalla
Activa el lector, usa solo el teclado (o los gestos en el móvil) y escribe datos inventados.
- **Orca** (Linux: Super + Alt + S en Ubuntu; en Xfce, ejecuta `orca`) y **NVDA** (Windows, gratis en nvaccess.org):
  1. Tab desde el principio: ✔ si se oye «Saltar al contenido», luego las pestañas y cada botón con su nombre.
  2. «Nuevo cliente»: escribe el NIF `123` y pulsa «Guardar cliente». ✔ si se oye el error y el foco va al campo.
  3. Corrige el NIF (`B00000000`) y guarda: ✔ si se oye «Cliente guardado» **una sola vez**.
  4. Editor: escribe, pulsa Esc (✔ si llega a la cinta), F7 (✔ si lee la palabra señalada), Ctrl + F.
  5. Hoja: Tab hasta la cuadrícula, flechas, escribe `=SUMA(1;2)` e Intro. ✔ si lee la celda, el valor y
     la fórmula, y cada cambio **una sola vez**. Prueba `=1/0`: ✔ si explica el error con palabras.
  6. Ajustes → «Ayuda de IA» → «Activar»: ✔ si lee la pregunta entera, con el nombre del servidor.
- **TalkBack** (Android): repite 1–3 y 5 con gestos (deslizar a la derecha = siguiente). ✔ si nada queda
  sin nombre y el teclado no tapa el campo que lees.
Apunta en la tabla qué lector, qué versión y qué falló.

## Tabla de resultados

| Fecha | Versión | Aparato | Apartados ✔ | Apartados ✖ y qué pasó |
|-------|---------|---------|-------------|-------------------------|
|       |         |         |             |                         |
