// Data: merchant, number, date, currency, paid_with, items of { name, price }.
#let receipt = cbor("data.cbor")

#let money(amount) = {
  let cents = int(calc.round(amount * 100))
  let fraction = calc.rem(cents, 100)
  [#calc.quo(cents, 100).#if fraction < 10 [0]#fraction]
}
#let rule = line(length: 100%, stroke: (thickness: 0.5pt, dash: "dashed"))

#set document(title: "Receipt " + receipt.number)
#set page(width: 80mm, height: auto, margin: 6mm)
#set text(font: "DejaVu Sans Mono", size: 8pt)

#align(center)[
  #text(11pt, weight: "bold", receipt.merchant) \
  #receipt.date · No. #receipt.number
]

#rule
#grid(
  columns: (1fr, auto),
  row-gutter: 0.9em,
  ..receipt.items.map(item => (item.name, money(item.price))).flatten(),
)
#rule
#grid(
  columns: (1fr, auto),
  row-gutter: 0.9em,
  strong[Total #receipt.currency], strong(money(receipt.items.map(item => item.price).sum())),
  [Paid with], receipt.paid_with,
)

#v(4mm)
#align(center)[Thank you.]
