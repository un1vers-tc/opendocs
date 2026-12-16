# Plantillas de Word

Puedes usar tu propio diseño de Word para facturas, presupuestos y albaranes.
Escribe en tu documento los datos entre llaves, por ejemplo `{numero}`, e
impórtalo en **Facturas y albaranes → Plantillas de Word**. Cuando guardes un
documento con «Guardar con mi plantilla», opendocx cambia cada dato entre
llaves por el valor de ese documento.

opendocx genera plantillas. Consulta con tu gestor su uso para facturar.

## Cómo empezar

1. En «Plantillas de Word», pulsa **Guardar plantilla de ejemplo (.dotx)**. Se
   guarda en tu carpeta de documentos con todos los datos ya puestos.
2. Ábrela en Word o LibreOffice y cámbiala a tu gusto: colores, letra,
   logotipo, textos. **No cambies lo que va entre llaves.**
3. Guárdala como **Documento de Word (.docx)**.
4. En «Plantillas de Word», elige el archivo, escribe un nombre y pulsa
   **Importar plantilla**. opendocx te dice si falta algún dato.
5. Abre un documento emitido y pulsa **Guardar con mi plantilla**.

## Datos que puedes usar

Las mayúsculas y las tildes dan igual: `{Número}` es lo mismo que `{numero}`.

| Escribe | Se cambia por |
|---|---|
| `{tipo}` | El tipo de documento: Factura, Factura rectificativa, Presupuesto o Albarán |
| `{numero}` | El número, por ejemplo 2026-001 |
| `{fecha}` | La fecha del documento (dd/mm/aaaa) |
| `{fecha_operacion}` | La fecha del trabajo (si no se indicó, la del documento) |
| `{vencimiento}` | La fecha de vencimiento (en blanco si no hay) |
| `{emisor_nombre}` | Tu nombre o razón social |
| `{emisor_nif}` | Tu NIF |
| `{emisor_direccion}` | Tu dirección (calle y número) |
| `{emisor_poblacion}` | Tu código postal, población y provincia |
| `{emisor_telefono}` | Tu teléfono |
| `{emisor_email}` | Tu correo electrónico |
| `{iban}` | Tu cuenta bancaria (IBAN) |
| `{cliente_nombre}` | El nombre o razón social del cliente |
| `{cliente_nif}` | El NIF del cliente |
| `{cliente_direccion}` | La dirección del cliente (calle y número) |
| `{cliente_poblacion}` | El código postal, población y provincia del cliente |
| `{cliente_pais}` | El país del cliente si no es España (en blanco si es España) |
| `{base}` | La base imponible |
| `{iva_porcentaje}` | El tipo de IVA (21 %) o «inversión del sujeto pasivo» |
| `{iva}` | La cuota de IVA |
| `{irpf_porcentaje}` | El porcentaje de retención de IRPF |
| `{irpf}` | La retención de IRPF (en negativo) |
| `{total}` | El total |
| `{texto_legal}` | Las menciones legales (inversión del sujeto pasivo, factura que se rectifica…) |
| `{notas}` | Las notas del documento |
| `{motivo_rectificacion}` | El motivo de una factura rectificativa. `{texto_legal}` ya lo incluye: úsalo solo si tu plantilla no lleva `{texto_legal}` |
| `{pie}` | El pie de página de tus documentos |

### Tabla de trabajos

Pon `{#lineas}` al principio de una fila de la tabla y `{/lineas}` al final de
la **misma fila**. La fila se repite una vez por cada trabajo. Dentro de esa
fila puedes usar:

| Escribe | Se cambia por |
|---|---|
| `{descripcion}` | La descripción del trabajo |
| `{cantidad}` | La cantidad, por ejemplo 12,5 |
| `{unidad}` | La unidad (m², ml, h, ud) |
| `{precio}` | El precio por unidad, sin IVA |
| `{importe}` | El importe del trabajo |

Ejemplo de fila (cuatro celdas):

| `{#lineas}{descripcion}` | `{cantidad} {unidad}` | `{precio}` | `{importe}{/lineas}` |
|---|---|---|---|

Deja encima una fila de títulos (Descripción, Cantidad, Precio unitario (sin IVA), Importe) y
márcala en Word como «Repetir como fila de encabezado»: así la tabla se lee
bien con lectores de pantalla y en varias páginas.

### Partes que solo salen a veces

Pon una parte entre `{#dato}` y `{/dato}` para que solo salga cuando ese dato
tiene valor. Si cada marca va sola en su párrafo, ese párrafo desaparece.

- `{#con_irpf}Retención IRPF ({irpf_porcentaje}): {irpf}{/con_irpf}` — solo si hay retención.
- `{#vencimiento}Vencimiento: {vencimiento}{/vencimiento}` — solo si hay fecha de vencimiento.
- `{#notas}Notas: {notas}{/notas}` — solo si hay notas.

### Logotipo

El logotipo no es un dato: pégalo como imagen en tu plantilla de Word y
ponle un texto alternativo (clic derecho → «Editar texto alternativo»).

## Avisos al importar

- **Faltan datos que una factura debe mostrar:** según el RD 1619/2012 una
  factura lleva número, fechas, nombre, NIF y dirección de las dos partes,
  descripción, cantidad y precio de cada trabajo, base, tipo y cuota de IVA,
  retención, total y las menciones legales. Esos datos son: `{tipo}` (para que un
  presupuesto o una rectificativa no salgan con el título «Factura»), `{numero}`,
  `{fecha}`, `{fecha_operacion}`, `{emisor_nombre}`, `{emisor_nif}`,
  `{emisor_direccion}`, `{emisor_poblacion}`, `{cliente_nombre}`,
  `{cliente_nif}`, `{cliente_direccion}`, `{cliente_poblacion}`, `{lineas}`
  con `{descripcion}`, `{cantidad}`, `{precio}` e `{importe}`, `{base}`,
  `{iva_porcentaje}`, `{iva}`, `{irpf}`, `{total}` y `{texto_legal}`.
  La plantilla se guarda, pero «Guardar con mi plantilla» no se ofrece en los
  documentos que necesitan un dato que no muestra: dice cuál falta.
- **Datos que opendocx no conoce:** quedan en blanco. Revisa cómo están escritos.
- **Datos de la tabla fuera de `{#lineas}…{/lineas}`:** quedan en blanco.
- **Llaves mal escritas** (una llave sin cerrar, `{/lineas}` sin `{#lineas}`…):
  la plantilla no se importa hasta corregirlas.
- Los archivos con macros (.docm, .dotm) no se aceptan.

## Preparar una plantilla paso a paso

Si tu factura de Word no tiene los datos entre llaves, pulsa **Preparar paso a
paso** en «Plantillas de Word» y abre el .docx:

1. **Poner un dato:** selecciona en la vista previa el texto que cambia (por
   ejemplo el número) o elige el párrafo en la lista y escribe esas palabras.
   Elige el dato y pulsa **Poner el dato**. La etiqueta se escribe en un solo
   trozo de texto, con el formato de la primera letra elegida.
2. **Tabla de trabajos:** elige la fila de ejemplo y qué va en cada celda. La
   fila se repite por cada trabajo; la de títulos se marca como fila de
   encabezado.
3. **Guardar:** se hacen las mismas comprobaciones que al importar.

«Lo que falta» dice qué datos obligatorios no tiene todavía. Los datos del
encabezado y del pie de página se escriben en Word. Todo se puede hacer solo
con el teclado (las listas sustituyen a la vista previa).

## Archivos de opendocx (.opendocx.json)

- **Plantillas:** «Guardar .opendocx.json» en la lista; se importan como
  cualquier plantilla y pasan las mismas comprobaciones (no se fía de las
  etiquetas ni de los colores del archivo). La misma plantilla con el mismo
  nombre no se añade dos veces.
- **Documentos:** «Guardar copia para opendocx» en el documento; se abren en
  «Ver documentos» → «Abrir un documento de opendocx». Nunca se cambia ni se
  renumera una factura emitida:
  - si el documento ya está, no se toca nada;
  - un documento emitido entra como **borrador nuevo**, sin número ni fechas;
    si se emite, tendrá un número nuevo de tu serie (no lo emitas si ya se
    envió al cliente);
  - una rectificativa solo entra si su factura está en este opendocx;
  - el cliente se busca por su NIF o se añade; uno borrado no se recupera.
- No llevan el logotipo. Un archivo de una versión más nueva, o con importes
  cambiados a mano, se rechaza.

## PDF con tu plantilla

- **PDF con mi plantilla:** el diseño de opendocx con el color de los títulos
  y la letra de tu plantilla. El diseño exacto es el del archivo de Word.
- **PDF exacto (LibreOffice):** solo aparece en un ordenador con LibreOffice
  instalado. Convierte tu plantilla rellenada con letras Liberation (nunca
  Arial); si el PDF no queda etiquetado, con idioma y título, no se guarda.

## Guardar como plantilla de Word (.dotx)

Cada plantilla importada, y la de ejemplo, se puede guardar como `.dotx`
(plantilla de Word). Es el mismo archivo con otro tipo de contenido: al
abrirlo, Word crea un documento nuevo a partir de él.

## Para desarrolladores

- Lista de datos y reglas: `crates/core/src/templates.rs` (`TAGS`,
  `LINE_TAGS`, `REQUIRED_TAGS`, `check_tags`). Rellenado y conversión .dotx:
  `src/lib/export/template.ts` (docxtemplater + pizzip). Plantilla de ejemplo:
  `src/lib/export/exampleTemplate.ts`.
- La plantilla se guarda como archivo por SHA-256 (`core::blobs`) y una fila
  en `templates` (`kind = 'docx_import'`, `source_blob = tagged_blob`). La
  primera importada es la que se usa; al borrar esa, pasa a la más reciente.
- Mapeo asistido: `src/lib/export/mapping.ts` + `TemplateMapper.svelte`.
  Archivos: `crates/core/src/portable.rs` (documentos) y
  `src/lib/export/opendocxFile.ts` (plantillas). PDF:
  `src/lib/export/templateLook.ts`, `crates/export/src/office.rs`.
- Los tests comprueban que `templateData` rellena exactamente `TAGS` y
  `LINE_TAGS`, y que la app explica cada dato en español.
