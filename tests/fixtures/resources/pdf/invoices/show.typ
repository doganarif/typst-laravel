#let invoice = cbor("data.cbor")

#assert.eq(invoice.number, "INV-7")
#assert.eq(invoice.total, 19.5)
#assert.eq(invoice.lines, 3)
#assert.eq(datetime.today().display(), "2031-05-17")
#assert.eq(datetime.today(offset: 2).display(), "2031-05-18")

Invoice #invoice.number
