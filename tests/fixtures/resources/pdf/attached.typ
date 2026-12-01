#let invoice = cbor("data.cbor")

#set document(title: "Invoice")
#pdf.attach(
  "factur-x.xml",
  bytes(invoice.xml),
  relationship: "alternative",
  mime-type: "application/xml",
  description: "Factur-X invoice",
)

Invoice
