// Layout of editor documents ("Word y Excel").
// All data comes from `sys.inputs.data` (JSON built in crates/export/src/editor.rs)
// and the embedded images from `sys.inputs.images` (bytes). User text is never
// written into this markup, so it cannot inject code.
#let d = json(bytes(sys.inputs.data))
#let images = sys.inputs.images

#set document(title: d.title)
#set text(
  font: d.style.font,
  size: d.style.size * 1pt,
  lang: "es",
  region: "ES",
  top-edge: "ascender",
  bottom-edge: "descender",
)
#set par(spacing: 0.9em)
// Absolute size: relative sizes would compound with raw's own 0.8em.
#show raw: set text(font: "Liberation Mono", size: d.style.size * 0.85pt)
#show link: set text(fill: rgb("#1a4fa0"))
#show link: underline
#show heading: set text(weight: "bold")
#show heading: set block(above: 1.2em, below: 0.7em)
// Heading sizes follow the document's text size (18 / 15 / 13 pt at 12 pt).
#show heading.where(level: 1): set text(size: 1.5em)
#show heading.where(level: 2): set text(size: 1.25em)
#show heading.where(level: 3): set text(size: 1.1em)
#show quote.where(block: true): set pad(left: 1.27cm)
#show quote.where(block: true): set text(style: "italic")

// Header and footer lines; `{página}` and `{páginas}` were turned into fields.
#let band-line(line) = {
  line
    .map(s => if s.t == "page" { counter(page).display() } else if s.t == "pages" {
      str(counter(page).final().first())
    } else { s.s })
    .join()
}
#let band(lines) = if lines.len() > 0 {
  context {
    set text(size: 9pt, fill: luma(60))
    align(center, lines.map(band-line).join(linebreak()))
  }
}

#set page(
  width: d.width * 1mm,
  height: d.height * 1mm,
  margin: (
    top: d.margins.at(0) * 1mm,
    right: d.margins.at(1) * 1mm,
    bottom: d.margins.at(2) * 1mm,
    left: d.margins.at(3) * 1mm,
  ),
  header: band(d.header),
  footer: band(d.footer),
)

#let aligns = (left: left, center: center, right: right, justify: left)

// Space between lines for a line spacing given as a multiple of single spacing.
#let leading(m) = calc.max(0.0, m * 1.15 - 1.12) * 1em

#let run(x) = {
  if x.t == "br" { return linebreak() }
  let c = if x.code { raw(x.s) } else { [#x.s] }
  if x.font != none { c = text(font: x.font, c) }
  if x.size != none { c = text(size: x.size * 1pt, c) }
  if x.b { c = strong(c) }
  if x.i { c = emph(c) }
  if x.u { c = underline(c) }
  if x.st { c = strike(c) }
  if x.link != none { c = link(x.link, c) }
  c
}

#let runs(xs) = xs.map(run).join()

#let shaped(b, body) = {
  set par(justify: b.align == "justify", leading: leading(b.spacing))
  let body = align(aligns.at(b.align), body)
  if b.indent > 0 { pad(left: b.indent * 1.27cm, body) } else { body }
}

#let render(b) = {
  if b.t == "p" {
    if b.inlines.len() == 0 { v(1.2em, weak: false) } else { shaped(b, par(runs(b.inlines))) }
  } else if b.t == "h" {
    shaped(b, heading(level: b.level, runs(b.inlines)))
  } else if b.t == "ul" {
    list(..b.items.map(it => it.map(render).join()))
  } else if b.t == "ol" {
    enum(start: b.start, ..b.items.map(it => it.map(render).join()))
  } else if b.t == "quote" {
    quote(block: true, b.blocks.map(render).join())
  } else if b.t == "code" {
    block(fill: luma(245), inset: 6pt, radius: 2pt, width: 100%, raw(b.text, block: true))
  } else if b.t == "hr" {
    line(length: 100%, stroke: 0.6pt + luma(120))
  } else if b.t == "img" {
    let alt = if b.alt != "" { b.alt } else { none }
    let picture = if b.width != none {
      image(images.at(b.index), width: b.width * 1pt, alt: alt)
    } else {
      layout(size => {
        let natural = measure(image(images.at(b.index))).width
        image(images.at(b.index), width: calc.min(natural, size.width), alt: alt)
      })
    }
    // No alternative text: a decorative image, which screen readers skip.
    if alt == none { pdf.artifact(picture) } else { picture }
  } else if b.t == "missing" {
    if b.alt != "" { par[\[#b.alt\]] }
  } else if b.t == "table" {
    let cell(c) = table.cell(colspan: c.colspan, rowspan: c.rowspan, {
      set text(weight: if c.header { "bold" } else { "regular" })
      c.blocks.map(render).join()
    })
    let head = b.rows.slice(0, b.header_rows).flatten()
    let body = b.rows.slice(b.header_rows).flatten()
    table(
      columns: (1fr,) * b.columns,
      inset: 5pt,
      stroke: 0.5pt + luma(110),
      ..if head.len() > 0 { (table.header(..head.map(cell)),) } else { () },
      ..body.map(cell),
    )
  }
}

#for b in d.blocks { render(b) }
