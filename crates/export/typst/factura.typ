// Layout of invoices, corrective invoices, quotes and delivery notes.
// All data comes from `sys.inputs.data` (JSON built in crates/export/src/pdf.rs);
// user text is never written into this markup, so it cannot inject code.
#let d = json(bytes(sys.inputs.data))

#set document(title: d.title, author: d.issuer.name)
#let accent = rgb(d.accent)
#set text(font: d.font, size: 10pt, lang: "es", region: "ES")
#set par(justify: false)
#set page(
  paper: "a4",
  margin: (x: 2cm, top: 2cm, bottom: 2.5cm),
  background: if d.draft {
    rotate(-35deg, text(size: 44pt, fill: luma(215), weight: "bold")[BORRADOR])
  },
  footer: context {
    set text(size: 8pt, fill: luma(80))
    if d.footer != "" [#d.footer]
    h(1fr)
    [Página #counter(page).display() de #counter(page).final().first()]
  },
)

#show heading: set text(fill: accent)

#let block-lines(lines) = lines.filter(l => l != "").join(linebreak())

#let logo-image = if d.logo {
  image("logo.png", height: 2cm, fit: "contain", alt: "Logotipo de " + d.issuer.name)
}

#if d.logo and d.logo_position == "center" {
  align(center, logo-image)
  v(0.4em)
}

#grid(
  columns: (1fr, 1fr),
  gutter: 1.5em,
  [
    #if d.logo and d.logo_position == "left" {
      logo-image
      v(0.4em)
    }
    #text(size: 13pt, weight: "bold")[#d.issuer.name] \
    #block-lines(d.issuer.lines)
  ],
  align(right)[
    #if d.logo and d.logo_position == "right" {
      logo-image
      v(0.4em)
    }
    #heading(level: 1, outlined: true)[#d.heading]
    #if d.number != "" [*Número:* #d.number \ ]
    #if d.issue_date != "" [*Fecha:* #d.issue_date \ ]
    #if d.operation_date != "" [*Fecha de la operación:* #d.operation_date \ ]
    #if d.due_date != "" [*Vencimiento:* #d.due_date]
  ],
)

#v(1em)
#block(width: 100%, inset: 0.8em, stroke: 0.75pt + accent, radius: 3pt)[
  #heading(level: 2)[Cliente]
  #if d.client.name != "" [*#d.client.name* \ ]
  #block-lines(d.client.lines)
]

#if d.rectifies != "" [
  #v(0.5em)
  #block(width: 100%, inset: 0.8em, fill: luma(240))[#d.rectifies]
]

#v(1em)
#heading(level: 2)[Detalle]
#table(
  columns: (1fr, auto, auto, auto),
  align: (left, right, right, right),
  stroke: (x, y) => if y == 0 { (bottom: 1.2pt + accent) } else { (bottom: 0.4pt + luma(170)) },
  inset: 6pt,
  table.header([*Descripción*], [*Cantidad*], [*Precio unitario (sin IVA)*], [*Importe*]),
  ..d.lines.map(l => (l.description, l.quantity, l.price, l.amount)).flatten(),
)

#v(0.5em)
#align(right)[
  #table(
    columns: (auto, auto),
    align: (left, right),
    stroke: none,
    inset: (x: 6pt, y: 4pt),
    ..d.totals.map(t => if t.strong { (strong(t.label), strong(t.value)) } else { (t.label, t.value) }).flatten(),
  )
]

#if d.legal.len() > 0 [
  #v(1em)
  #for line in d.legal [#line \ ]
]

#if d.payment.len() > 0 [
  #v(1em)
  #heading(level: 2)[Forma de pago]
  #for line in d.payment [#line \ ]
]

#if d.notes != "" [
  #v(1em)
  #heading(level: 2)[Notas]
  #d.notes
]
