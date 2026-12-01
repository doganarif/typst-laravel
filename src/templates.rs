use std::fs;

use laravel::Application;
use laravel::console::{Console, command};

const TEMPLATES: [(&str, &str); 5] = [
    ("invoice", include_str!("../templates/invoice.typ")),
    ("receipt", include_str!("../templates/receipt.typ")),
    ("letter", include_str!("../templates/letter.typ")),
    ("report", include_str!("../templates/report.typ")),
    ("card", include_str!("../templates/card.typ")),
];

/// Copy a starter template into resources/pdf.
#[command("typst:template")]
pub async fn template(
    /// The template to copy: invoice, receipt, letter, report or card.
    name: String,
    console: &mut Console,
    app: &Application,
) -> laravel::Result<()> {
    let Some((_, source)) = TEMPLATES.iter().find(|(known, _)| *known == name) else {
        return Err(laravel::Error::msg(format!("There is no `{name}` template.")));
    };
    let directory = app.config().app.resource_path("pdf");
    let path = directory.join(format!("{name}.typ"));
    if path.exists() {
        return Err(laravel::Error::msg(format!("{} already exists.", path.display())));
    }

    fs::create_dir_all(directory)?;
    fs::write(&path, source)?;
    console.success(format!("Created {}.", path.display()));

    Ok(())
}
