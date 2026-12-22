# Declaración de accesibilidad de opendocx

opendocx quiere poder usarse por cualquier persona. El objetivo es cumplir las
**Pautas de Accesibilidad para el Contenido Web (WCAG) 2.2, nivel AA**, que son la referencia de
la norma europea EN 301 549, del Acta Europea de Accesibilidad y de la Sección 508 de EE. UU.

Esta declaración describe un objetivo y el estado de las comprobaciones. No es una certificación.

## Qué nos proponemos

Esto es lo que se aplica en todas las pantallas: «Facturas y albaranes», «Word y Excel» (editor
y hoja de cálculo) y «Ajustes».

- **Teclado:** todo se puede usar sin ratón. El foco siempre se ve y sigue un orden lógico. Hay un
  enlace «Saltar al contenido» al principio.
- **Lectores de pantalla:** HTML semántico, etiquetas en todos los campos y avisos anunciados
  (por ejemplo, «Factura guardada»).
- **Contraste:** al menos 4,5:1 en el texto y 3:1 en los controles, en tema claro y oscuro. Una
  prueba automática lo comprueba en cada cambio.
- **Color:** nunca es la única forma de dar una información (por ejemplo, «pagada» o «pendiente»
  llevan también texto e icono).
- **Tamaño del texto:** se puede ampliar al 200 % sin perder contenido. En Android se respeta el
  tamaño de letra del sistema.
- **Botones grandes:** como mínimo 24 × 24 px; en «Facturas y albaranes» y «Ajustes», 44 × 44 px.
- **Errores:** mensajes claros junto al campo, con instrucciones para corregirlos.
- **Movimiento:** se respeta la opción «reducir movimiento» y no hay destellos.
- **Documentos exportados:** los PDF llevan título, idioma y orden de lectura (PDF etiquetado);
  los .docx usan títulos reales, cabeceras de tabla y texto alternativo en las imágenes; las
  páginas web exportadas llevan `lang="es"`. En una plantilla de Word tuya, la estructura depende
  de tu archivo (ver `docs/PLANTILLAS.md`).

## Editor de documentos con teclado

- **Cinta de opciones:** las flechas izquierda y derecha pasan de una pestaña a otra y de un botón
  a otro; Tab va a la siguiente barra. Los botones de formato devuelven el foco al texto.
- **Esc** sale del texto y lleva a la cinta.
- **Ctrl + F** buscar, **Ctrl + H** reemplazar, **F7** corrector,
  **Ctrl + S** guardar ahora.
- El panel del corrector mantiene el foco y lee en voz alta cada palabra que señala.
- **Zoom** de la página del 100 % al 200 % (empieza en el tamaño de texto de Ajustes).

## Hoja de cálculo con teclado

La hoja es una cuadrícula con una sola parada de Tab: Tab entra en la celda activa y el
siguiente Tab sale de la hoja.

- **Flechas:** cambian de celda. Ctrl + flecha va al borde; Inicio y Fin, al principio y al final
  de la fila (con Ctrl, de la hoja); Re Pág y Av Pág, 10 filas.
- **Mayúsculas + flechas:** seleccionan varias celdas; el formato de los números y Supr se
  aplican a todas.
- **Intro o F2:** escribir en la celda (las flechas mueven el cursor dentro del texto). También
  se puede empezar a escribir directamente; entonces una flecha guarda y pasa a la celda de al lado.
- **Intro** guarda y baja; **Tab** guarda y va a la derecha; **Esc** cancela.
- **«Celda»:** escribe B3 o B2:B6 y pulsa Intro para ir allí. **«Contenido»** muestra la fórmula
  de la celda activa y también sirve para escribir (es lo más cómodo en el móvil).
- El lector de pantalla lee la celda, su valor y su fórmula; si hay un error, lo explica con
  palabras (por ejemplo, «Se está dividiendo entre cero…»).

## Plantillas de Word paso a paso

La vista previa del documento se puede recorrer con el teclado, pero elegir texto en ella es
cómodo solo con ratón o dedo. Para teclado y lector de pantalla están las listas «Párrafo» y
«Fila de la tabla», que hacen lo mismo.

## Estado de las comprobaciones

| Comprobación | Estado |
|---|---|
| Pruebas automáticas de contraste (claro y oscuro) | Hecha en cada cambio |
| Navegación por teclado (pestañas, formularios, cinta, cuadrícula) | Hecha (pruebas automáticas) |
| Ampliación al 200 % en pantalla de móvil | Hecha en Chromium a 320 px; pendiente en Android |
| Revisión automática con axe-core de cada pantalla | Hecha en cada cambio |
| Orca (Linux) | Pendiente: pasos en `docs/PRUEBAS-DISPOSITIVO.md` §9 |
| NVDA (Windows) | Pendiente: pasos en `docs/PRUEBAS-DISPOSITIVO.md` §9 |
| TalkBack (Android) | Pendiente: pasos en `docs/PRUEBAS-DISPOSITIVO.md` §9 |

## Limitaciones conocidas

- Aún no se ha probado con lectores de pantalla reales (Orca, NVDA, TalkBack) ni con el tamaño
  de letra de Android: solo con pruebas automáticas.
- Hoja de cálculo: las celdas de una selección se distinguen solo por un fondo suave; la fila y
  la columna se marcan en las cabeceras (invertidas y subrayadas). La hoja se abre en «modo fácil»: cada casilla se nombra con palabras («Importe de Tornillos»), las sumas se explican («Se calcula solo: es la suma de «Importe»») y no se ven fórmulas; «Ver como Excel» las enseña. Se puede deshacer y rehacer (Ctrl+Z, Ctrl+Y) y copiar, cortar y pegar (Ctrl+C, Ctrl+X, Ctrl+V), también con botones.
- La hoja de cálculo se desplaza en horizontal y en vertical, como cualquier tabla de datos.
- Las licencias de terceros están en inglés, que es el idioma de esos textos.
- Un PDF «exacto» hecho con LibreOffice depende de LibreOffice; opendocx solo lo guarda si sale
  etiquetado, con idioma y título.

## Avisar de un problema

Si algo no te resulta accesible, abre una incidencia en el repositorio del proyecto describiendo
qué pantalla es, qué intentabas hacer y qué tecnología de apoyo usas.
