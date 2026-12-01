// A 1200 × 630 social card, rendered with `png`. Data: title, subtitle, site.
#let card = cbor("data.cbor")

#set page(width: 600pt, height: 315pt, margin: 40pt, fill: rgb("#101827"))
#set text(fill: white)

#place(top + left, text(11pt, fill: rgb("#93a4bd"), tracking: 0.1em, upper(card.site)))
#place(horizon + left, block(width: 85%)[
  #text(32pt, weight: "bold", card.title)
  #v(4pt)
  #text(15pt, fill: rgb("#c7d2e3"), card.subtitle)
])
#place(bottom + left, line(length: 60pt, stroke: 3pt + rgb("#f97316")))
