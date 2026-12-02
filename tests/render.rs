use std::time::Instant;
use std::{env, fs};

use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use typst_laravel::{Typst, TypstServiceProvider};

fn configure(base: &str) -> ApplicationBuilder {
    Application::configure().for_testing(base).with_providers(|providers| {
        providers.add(TypstServiceProvider);
    })
}

fn create() -> Application {
    configure(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/invoice", async |typst: Inject<Typst>| {
                    typst
                        .pdf(
                            "invoices.show",
                            &json!({ "number": "INV-7", "total": 19.5, "lines": 3 }),
                        )
                        .await
                });
            });
        })
        .create()
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|window| window == text.as_bytes())
}

#[laravel::test(app = create)]
async fn a_template_renders_with_its_data_on_the_application_clock(app: Application) {
    app.travel_to("2031-05-17T23:30:00Z".parse::<Timestamp>().unwrap());

    let response = app.get("/invoice").await;

    response.assert_ok().assert_header("content-type", "application/pdf");
    assert!(response.text().starts_with("%PDF-"));
}

#[laravel::test(app = create)]
async fn a_compile_error_names_the_place_and_keeps_the_hints(app: Application) {
    let error = app.resolve::<Typst>().await.pdf("broken", &()).await.unwrap_err();

    assert!(
        error
            .to_string()
            .starts_with("broken.typ:3:2: unknown variable: ab\n  hint: ")
    );
}

#[laravel::test(app = create)]
async fn an_archival_pdf_is_a_pdf_a_3_that_carries_its_attachment(app: Application) {
    let typst = app.resolve::<Typst>().await;

    let pdf = typst
        .archival("attached", &json!({ "xml": "<invoice/>" }))
        .await
        .unwrap();

    assert!(contains(&pdf.0, "<pdfaid:part>3</pdfaid:part>"));
    assert!(contains(&pdf.0, "factur-x.xml"));
}

#[laravel::test(app = create)]
async fn a_factur_x_invoice_names_its_profile_and_carries_the_xml(app: Application) {
    let typst = app.resolve::<Typst>().await;
    let xml = "<ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>urn:factur-x.eu:1p0:minimum</ram:ID>\
               </ram:GuidelineSpecifiedDocumentContextParameter>";

    let pdf = typst.factur_x("invoice", &invoice(1), xml).await.unwrap();

    assert!(contains(&pdf.0, "<fx:ConformanceLevel>MINIMUM</fx:ConformanceLevel>"));
    assert!(contains(&pdf.0, "/Prev "));
    assert!(pdf.0.ends_with(b"%%EOF\n"));
    assert!(
        typst
            .factur_x("attached", &json!({ "xml": "" }), "<Invoice/>")
            .await
            .is_err()
    );
}

#[laravel::test(app = create)]
async fn a_png_is_the_first_page_as_an_image(app: Application) {
    let png = app.resolve::<Typst>().await.png("invoice", &invoice(1)).await.unwrap();

    assert!(png.0.starts_with(b"\x89PNG"));
}

#[laravel::test(app = create)]
async fn a_fake_records_what_it_is_asked_to_render(app: Application) {
    let typst = app.swap(Typst::fake());

    app.get("/invoice").await.assert_ok();

    typst.assert_rendered("invoices.show", |data| data["number"] == "INV-7");
}

#[laravel::test]
async fn every_starter_template_installs_and_renders_its_sample() {
    let base = env::temp_dir().join(format!("typst-laravel-{}", std::process::id()));
    let app = configure(base.to_str().unwrap()).create();
    let sample = |name: &str| -> Value {
        let path = format!("{}/tests/samples/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };

    for name in ["invoice", "receipt", "letter", "report", "card"] {
        app.command(&format!("typst:template {name}")).await.assert_successful();
    }
    app.command("typst:template invoice").await.assert_failed();

    let typst = app.resolve::<Typst>().await;
    app.scope(async || {
        for name in ["receipt", "letter", "report"] {
            typst.pdf(name, &sample(name)).await.unwrap();
        }
        typst.archival("invoice", &sample("invoice")).await.unwrap();
        typst.png("card", &sample("card")).await.unwrap();
    })
    .await;

    fs::remove_dir_all(base).unwrap();
}

fn invoice(number: u32) -> Value {
    let lines: Vec<_> = (1..=30)
        .map(|qty| json!({ "name": format!("Item {qty}"), "qty": qty, "price": 9.5 }))
        .collect();

    json!({ "number": number, "customer": "Globex AG", "lines": lines })
}

/// `cargo test --release -- --ignored --nocapture`
#[laravel::test(app = create)]
#[ignore = "a benchmark, not a check"]
async fn a_thirty_line_invoice_is_timed(app: Application) {
    let typst = app.resolve::<Typst>().await;

    let mut times = Vec::new();
    for number in 0..200 {
        let invoice = invoice(number);
        let started = Instant::now();
        typst.pdf("invoice", &invoice).await.unwrap();
        times.push(started.elapsed());
    }

    let first = times[0];
    times.sort();
    println!("first render {first:?}, median of the rest {:?}", times[100]);
}
