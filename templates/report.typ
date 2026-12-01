// Data: title, author, date, sections of { heading, body (paragraphs) },
// and optionally subtitle and table of { columns, rows }.
#let report = cbor("data.cbor")

#set document(title: report.title, author: report.author)
#set page(
  paper: "a4",
  margin: (x: 2.5cm, y: 2.8cm),
  header: context if here().page() > 1 { text(8pt, fill: luma(110), report.title) },
  footer: context align(center, text(8pt, fill: luma(110))[#here().page() / #counter(page).final().first()]),
)
#set text(size: 10.5pt)
#set par(justify: true, spacing: 1.1em)
#set heading(numbering: "1.")
#show heading: it => block(above: 1.6em, below: 0.9em, it)

#block(below: 16pt, text(24pt, weight: "semibold", report.title))
#if "subtitle" in report { block(below: 12pt, text(13pt, fill: luma(90), report.subtitle)) }
#text(fill: luma(110))[#report.author · #report.date]
#v(0.4cm)
#line(length: 100%, stroke: 0.6pt)

#for section in report.sections [
  = #section.heading
  #section.body.map(par).join()
]

#if "table" in report {
  v(0.6cm)
  table(
    columns: report.table.columns.len(),
    inset: (x: 0pt, y: 6pt),
    column-gutter: 2em,
    stroke: none,
    table.header(..report.table.columns.map(strong)),
    table.hline(stroke: 0.6pt),
    ..report.table.rows.flatten().map(str),
  )
}
