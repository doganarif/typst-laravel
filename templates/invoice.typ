// Data: number, date, due, currency, tax_rate (percent), lines of { description, quantity, unit_price },
// seller and buyer of { name, address (lines) }, and optionally seller.vat_id, notes and xml.
// With xml, the Factur-X XML of the invoice, render it with `archival` to attach it.
#let invoice = cbor("data.cbor")

#let money(amount) = {
  let cents = int(calc.round(amount * 100))
  let fraction = calc.rem(cents, 100)
  [#calc.quo(cents, 100).#if fraction < 10 [0]#fraction #invoice.currency]
}
#let net = invoice.lines.map(line => line.quantity * line.unit_price).sum()
#let tax = net * invoice.tax_rate / 100
#let label(body) = text(8pt, fill: luma(110), tracking: 0.08em, upper(body))

#set document(title: "Invoice " + invoice.number, author: invoice.seller.name)
#set page(
  paper: "a4",
  margin: (x: 2.2cm, top: 2.4cm, bottom: 2.8cm),
  footer: context {
    set text(8pt, fill: luma(110))
    let pages = counter(page).final().first()
    grid(
      columns: (1fr, auto),
      if "vat_id" in invoice.seller [#invoice.seller.name · VAT ID #invoice.seller.vat_id],
      if pages > 1 [Page #here().page() of #pages],
    )
  },
)
#set text(size: 10pt)
#if "xml" in invoice {
  pdf.attach(
    "factur-x.xml",
    bytes(invoice.xml),
    relationship: "alternative",
    mime-type: "application/xml",
    description: "Factur-X invoice",
  )
}

#grid(
  columns: (1fr, auto),
  [
    #text(20pt, weight: "semibold", invoice.seller.name) \
    #text(fill: luma(90), invoice.seller.address.join(linebreak()))
  ],
  grid(
    columns: 2,
    column-gutter: 1.2em,
    row-gutter: 0.7em,
    align: (left, right),
    label[Invoice], strong(invoice.number),
    label[Date], invoice.date,
    label[Due], invoice.due,
  ),
)

#v(1.4cm)
#label[Billed to] \
#strong(invoice.buyer.name) \
#invoice.buyer.address.join(linebreak())

#v(1cm)
#table(
  columns: (1fr, auto, auto, auto),
  align: (left, right, right, right),
  inset: (x: 0pt, y: 7pt),
  column-gutter: 1.6em,
  stroke: none,
  table.header(label[Description], label[Qty], label[Unit price], label[Amount]),
  table.hline(stroke: 0.6pt),
  ..invoice.lines.map(line => (
    line.description,
    str(line.quantity),
    money(line.unit_price),
    money(line.quantity * line.unit_price),
  )).flatten(),
  table.hline(stroke: 0.6pt),
)

#align(right, block(breakable: false, grid(
  columns: 2,
  column-gutter: 2.4em,
  row-gutter: 0.8em,
  align: (left, right),
  [Net], money(net),
  [VAT #invoice.tax_rate%], money(tax),
  strong[Total], strong(money(net + tax)),
)))

#if "notes" in invoice [
  #v(1cm)
  #label[Notes] \
  #invoice.notes
]
