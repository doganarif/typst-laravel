//! Typst for Laravel Rust: PDFs and images rendered in-process, without Chrome.
//!
//! Templates are [Typst](https://typst.app) files in `resources/pdf`. Each one reads the data it
//! is rendered with from `data.cbor`:
//!
//! ```typst
//! #let invoice = cbor("data.cbor")
//!
//! Invoice #invoice.number
//! ```
//!
//! Register [`TypstServiceProvider`], then inject [`Typst`] and return what it renders:
//!
//! ```no_run
//! use laravel::container::Inject;
//! use typst_laravel::{Pdf, Typst};
//!
//! async fn show(typst: Inject<Typst>) -> laravel::Result<Pdf> {
//!     typst.pdf("invoice", &serde_json::json!({ "number": "INV-7" })).await
//! }
//! ```

#![warn(missing_docs)]

mod factur_x;
mod templates;
mod world;

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ciborium::Value as Cbor;
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::{IntoResponse, Response, header};
use serde::Serialize;
use serde_json::Value as Json;

use crate::factur_x::Invoice;
use crate::world::{Engine, Format};

/// Registers [`Typst`] for the templates in `resources/pdf`, and the `typst:template` command.
#[derive(Debug)]
pub struct TypstServiceProvider;

impl ServiceProvider for TypstServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| Ok(Typst::new(app.config().app.resource_path("pdf"))));
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}

/// Renders Typst templates.
pub struct Typst(Mode);

enum Mode {
    Live(Arc<Engine>),
    Fake(Mutex<Vec<(String, Json)>>),
}

impl Typst {
    /// Creates a renderer for the templates and fonts in `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self(Mode::Live(Arc::new(Engine::new(root.into()))))
    }

    /// Creates a renderer for tests, which records what it is asked to render and returns no bytes.
    #[must_use]
    pub fn fake() -> Self {
        Self(Mode::Fake(Mutex::default()))
    }

    /// Renders `template` to a PDF, with `data` as its `data.cbor`.
    ///
    /// Dots in the name are directories, so `invoices.show` is `invoices/show.typ`.
    ///
    /// # Errors
    ///
    /// Returns an error when `data` can't be serialized, or when the template fails to compile. A
    /// compile error lists each failure as `file:line:column: message`.
    pub async fn pdf(&self, template: &str, data: &impl Serialize) -> laravel::Result<Pdf> {
        self.render(template, data, Format::Pdf).await.map(Pdf)
    }

    /// Renders `template` to a PDF/A-3b: the archival standard, which may carry attachments such
    /// as the XML of an electronic invoice.
    ///
    /// # Errors
    ///
    /// Returns an error as [`pdf`](Self::pdf) does, or when the document breaks the standard.
    pub async fn archival(&self, template: &str, data: &impl Serialize) -> laravel::Result<Pdf> {
        self.render(template, data, Format::Archival).await.map(Pdf)
    }

    /// Renders `template` to a Factur-X (`ZUGFeRD`) invoice: a PDF/A-3b that carries `xml`, the same
    /// invoice as EN 16931 XML, and names its profile in the metadata.
    ///
    /// The template needs no change. The profile is read from the XML.
    ///
    /// # Errors
    ///
    /// Returns an error as [`archival`](Self::archival) does, or when `xml` names no Factur-X 1.0 profile.
    pub async fn factur_x(&self, template: &str, data: &impl Serialize, xml: &str) -> laravel::Result<Pdf> {
        self.render(template, data, Format::Invoice(Invoice::new(xml)?))
            .await
            .map(Pdf)
    }

    /// Renders the first page of `template` to a PNG, at two pixels per point.
    ///
    /// # Errors
    ///
    /// Returns an error as [`pdf`](Self::pdf) does.
    pub async fn png(&self, template: &str, data: &impl Serialize) -> laravel::Result<Png> {
        self.render(template, data, Format::Png).await.map(Png)
    }

    /// Asserts that a [`fake`](Self::fake) rendered `template` with data that `matches`.
    ///
    /// # Panics
    ///
    /// Panics when it didn't, or when the renderer is not a fake.
    pub fn assert_rendered(&self, template: &str, matches: impl Fn(&Json) -> bool) {
        let Mode::Fake(rendered) = &self.0 else {
            panic!("Typst is not faked");
        };
        let rendered = rendered.lock().unwrap_or_else(PoisonError::into_inner);

        assert!(
            rendered.iter().any(|(name, data)| name == template && matches(data)),
            "`{template}` was not rendered with matching data, only {rendered:?}",
        );
    }

    async fn render(&self, template: &str, data: &impl Serialize, format: Format) -> laravel::Result<Vec<u8>> {
        let data = serde_json::to_value(data)?;
        let engine = match &self.0 {
            Mode::Live(engine) => Arc::clone(engine),
            Mode::Fake(rendered) => {
                rendered
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((template.to_owned(), data));
                return Ok(Vec::new());
            }
        };
        let main = format!("{}.typ", template.replace('.', "/"));
        let now = laravel::now();
        let mut encoded = Vec::new();
        ciborium::into_writer(&cbor(data), &mut encoded)?;

        laravel::task::spawn_blocking(move || engine.render(&main, encoded, &now, &format)).await?
    }
}

impl fmt::Debug for Typst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Typst").finish_non_exhaustive()
    }
}

/// Laravel turns on `serde_json`'s `arbitrary_precision`, under which only `serde_json` itself reads
/// a JSON number as a number: Typst's `json()`, and CBOR written straight from the data, see a map.
fn cbor(json: Json) -> Cbor {
    match json {
        Json::Null => Cbor::Null,
        Json::Bool(flag) => Cbor::Bool(flag),
        Json::Number(number) => number
            .as_i64()
            .map(Cbor::from)
            .or_else(|| number.as_f64().map(Cbor::from))
            .unwrap_or_else(|| Cbor::Text(number.to_string())),
        Json::String(text) => Cbor::Text(text),
        Json::Array(items) => Cbor::Array(items.into_iter().map(cbor).collect()),
        Json::Object(fields) => Cbor::Map(
            fields
                .into_iter()
                .map(|(key, value)| (Cbor::Text(key), cbor(value)))
                .collect(),
        ),
    }
}

/// A rendered PDF and its bytes. Returned from a handler, it opens in the browser.
#[derive(Clone, Debug)]
pub struct Pdf(pub Vec<u8>);

impl IntoResponse for Pdf {
    fn into_response(self) -> Response {
        ([(header::CONTENT_TYPE, "application/pdf")], self.0).into_response()
    }
}

/// A rendered PNG and its bytes, which a handler may return as they are.
#[derive(Clone, Debug)]
pub struct Png(pub Vec<u8>);

impl IntoResponse for Png {
    fn into_response(self) -> Response {
        ([(header::CONTENT_TYPE, "image/png")], self.0).into_response()
    }
}
