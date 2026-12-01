// Data: date, subject, body (paragraphs), closing, signature,
// sender and recipient of { name, address (lines) }.
#let letter = cbor("data.cbor")

#set document(title: letter.subject, author: letter.sender.name)
#set page(paper: "a4", margin: (x: 2.5cm, top: 2.7cm, bottom: 2.5cm))
#set text(size: 11pt)
#set par(justify: true, spacing: 1.2em)

#text(8pt, fill: luma(110))[#letter.sender.name · #letter.sender.address.join(" · ")]

#v(1.2cm)
#letter.recipient.name \
#letter.recipient.address.join(linebreak())

#v(1.6cm)
#align(right, letter.date)

#strong(letter.subject)

#v(0.4cm)
#letter.body.map(par).join()

#v(0.8cm)
#letter.closing

#v(1.2cm)
#letter.signature
