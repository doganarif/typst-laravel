#let invoice = cbor("data.cbor")

#set page(paper: "a4", margin: 2cm)
#set text(size: 10pt)

#grid(
  columns: (1fr, auto),
  [
    #text(18pt, weight: "bold")[Acme GmbH] \
    Musterstraße 1, 10115 Berlin
  ],
  align(right)[
    #text(14pt)[Invoice #invoice.number] \
    #datetime.today().display()
  ],
)

#v(1cm)
*Bill to:* #invoice.customer

#table(
  columns: (1fr, auto, auto, auto),
  align: (left, right, right, right),
  table.header[*Item*][*Qty*][*Price*][*Total*],
  ..invoice.lines.map(line => (line.name, str(line.qty), str(line.price), str(line.qty * line.price))).flatten(),
)

#align(right)[*Total: #invoice.lines.map(line => line.qty * line.price).sum() EUR*]
