# Typst for Laravel

[![Crates.io](https://img.shields.io/crates/v/typst-laravel.svg)](https://crates.io/crates/typst-laravel)
[![Docs](https://docs.rs/typst-laravel/badge.svg)](https://docs.rs/typst-laravel)
[![CI](https://github.com/doganarif/typst-laravel/actions/workflows/ci.yml/badge.svg)](https://github.com/doganarif/typst-laravel/actions/workflows/ci.yml)

PDFs and images for [Laravel Rust](https://laravel.com/rust) without Chrome.

Templates are [Typst](https://typst.app) files, compiled inside your application. There is no browser
to install, no process to start and no service to call. A thirty-line invoice renders in about a
millisecond.

<img src="https://raw.githubusercontent.com/doganarif/typst-laravel/main/art/invoice.png" width="420" alt="The starter invoice template">

## Install

```sh
cargo add typst-laravel
```

Register the provider in `src/app.rs`:

```rust
.with_providers(|providers| {
    providers.add(typst_laravel::TypstServiceProvider);
})
```

## Templates

Templates live in `resources/pdf`. Start from one of the five that ship with the crate, `invoice`,
`receipt`, `letter`, `report` and `card`:

```sh
laravel typst:template invoice
```

Or write your own. A template reads the data it is rendered with from `data.cbor`:

```typst
// resources/pdf/invoice.typ
#let invoice = cbor("data.cbor")

= Invoice #invoice.number

#table(
  columns: (1fr, auto),
  ..invoice.lines.map(line => (line.description, str(line.unit_price))).flatten(),
)
```

Dots in a template name are directories: `invoices.show` is `resources/pdf/invoices/show.typ`.
Templates can import each other and load images from the same directory. `datetime.today()` follows
the application clock, so it can be moved in tests.

## Render

Inject `Typst` and render with anything that implements `Serialize`:

```rust
use laravel::container::Inject;
use typst_laravel::{Pdf, Typst};

pub async fn show(invoice: Invoice, typst: Inject<Typst>) -> laravel::Result<Pdf> {
    typst.pdf("invoice", &invoice).await
}
```

Returning the `Pdf` opens it in the browser. Its bytes are public, so a download is one line:

```rust
Download::new("invoice.pdf", typst.pdf("invoice", &invoice).await?.0)
```

`png` renders the first page as an image at two pixels per point, so a 600pt × 315pt page becomes a
1200 × 630 social card:

```rust
typst.png("card", &post).await
```

A template that fails to compile returns an error naming the place, with Typst's hints:

```text
invoice.typ:12:5: unknown variable: invocie
```

## Electronic invoices

`factur_x` renders a Factur-X (ZUGFeRD) invoice: a PDF/A-3b that carries the invoice as XML and
names its profile in the metadata. Any template works unchanged, and the profile is read from the
XML:

```rust
typst.factur_x("invoice", &invoice, &xml).await
```

The files it writes pass the Mustang 2.26.0 validator (PDF/A-3b, metadata and XML) for the MINIMUM,
BASIC WL, BASIC, EN 16931 and EXTENDED profiles, checked with the official sample invoices.

This crate does not create the XML, and it can't check that the page shows what the XML says. That
part is yours. XRechnung is not supported.

`archival` renders a plain PDF/A-3b, for documents that only need to be archived. A template can
attach files to it with `pdf.attach`.

## Testing

Swap in a fake to assert what was rendered without compiling anything:

```rust
let typst = app.swap(Typst::fake());

app.get("/invoices/7").await.assert_ok();

typst.assert_rendered("invoice", |data| data["number"] == "INV-7");
```

## Fonts

Typst's own fonts are built in: Libertinus Serif, New Computer Modern and DejaVu Sans Mono. Font
files anywhere under `resources/pdf` are found at startup. System fonts are never used, so a PDF
looks the same on every machine.

## Limits

- Templates are Typst, not HTML. Existing views can't be reused.
- Typst packages (`@preview/...`) are not loaded. Rendering never touches the network.

## Speed

On an Apple M3 Ultra, the thirty-line invoice in `tests/fixtures` takes about 6 ms on its first
render and 1 ms after that. Headless Chrome, started once per PDF, took about 450 ms to print a
comparable HTML invoice on the same machine.

Typst's cache stays warm for about 25 templates in rotation. Past that a render takes about 5 ms.

```sh
cargo test --release -- --ignored --nocapture
```

## License

MIT. Not affiliated with Laravel or Typst.
