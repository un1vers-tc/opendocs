# Declaración de accesibilidad de opendocx

opendocx quiere poder usarse por cualquier persona. El objetivo es cumplir las
**Pautas de Accesibilidad para el Contenido Web (WCAG) 2.2, nivel AA**, que son la referencia de
la norma europea EN 301 549, del Acta Europea de Accesibilidad y de la Sección 508 de EE. UU.

Esta declaración describe un objetivo y el estado de las comprobaciones. No es una certificación.

## Qué nos proponemos

La aplicación está en desarrollo. Esto es lo que aplicamos a cada pantalla a medida que se
construye; hoy solo existe la estructura base (secciones, tema y ajustes).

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
- **Botones grandes:** como mínimo 24 × 24 px; en «Facturas y albaranes», 44 × 44 px.
- **Errores:** mensajes claros junto al campo, con instrucciones para corregirlos.
- **Movimiento:** se respeta la opción «reducir movimiento» y no hay destellos.
- **Documentos exportados:** los PDF llevan título, idioma y orden de lectura; los .docx usan
  títulos reales y cabeceras de tabla.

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

## Estado de las comprobaciones

| Comprobación | Estado |
|---|---|
| Pruebas automáticas de contraste (claro y oscuro) | Hecha en cada cambio |
| Navegación por teclado de las pestañas principales | Hecha (prueba automática) |
| Ampliación al 200 % en pantalla de móvil | Hecha en Chromium a 360 px; pendiente en Android |
| Revisión automática con axe-core de las tres secciones | Hecha en cada cambio |
| Orca (Linux) | Pendiente |
| NVDA (Windows) | Pendiente |
| TalkBack (Android) | Pendiente |

## Limitaciones conocidas

- La aplicación está en desarrollo: las pantallas de facturas, el editor y la hoja de cálculo
  todavía no existen y se revisarán cuando se construyan.

## Avisar de un problema

Si algo no te resulta accesible, abre una incidencia en el repositorio del proyecto describiendo
qué pantalla es, qué intentabas hacer y qué tecnología de apoyo usas.
