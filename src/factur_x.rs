//! Factur-X (`ZUGFeRD`) invoices: a PDF/A-3b that carries the invoice as XML and says so in its metadata.

use typst::foundations::Bytes;

/// The file Typst compiles for an invoice: the template, then the attachment.
pub(crate) const MAIN: &str = "factur-x.typ";

const NAMESPACE: &str = "urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#";
const SCHEMAS: &str = "<pdfaExtension:schemas><rdf:Bag>";

/// The profiles of Factur-X 1.0, each by the guideline its XML names.
const PROFILES: [(&str, &str); 5] = [
    ("urn:factur-x.eu:1p0:minimum", "MINIMUM"),
    ("urn:factur-x.eu:1p0:basicwl", "BASIC WL"),
    ("urn:cen.eu:en16931:2017#compliant#urn:factur-x.eu:1p0:basic", "BASIC"),
    ("urn:cen.eu:en16931:2017", "EN 16931"),
    (
        "urn:cen.eu:en16931:2017#conformant#urn:factur-x.eu:1p0:extended",
        "EXTENDED",
    ),
];

pub(crate) struct Invoice {
    xml: String,
    profile: &'static str,
}

impl Invoice {
    pub(crate) fn new(xml: &str) -> laravel::Result<Self> {
        let guideline = xml
            .split("GuidelineSpecifiedDocumentContextParameter")
            .nth(1)
            .and_then(|context| context.split("ID>").nth(1))
            .and_then(|id| id.split('<').next())
            .map_or("", str::trim);
        let Some((_, profile)) = PROFILES.iter().find(|(known, _)| *known == guideline) else {
            return Err(laravel::Error::msg(format!(
                "Factur-X: `{guideline}` is not a guideline of a Factur-X 1.0 profile"
            )));
        };

        Ok(Self {
            xml: xml.to_owned(),
            profile,
        })
    }

    /// The XML, and the file that attaches it to `template`, for Typst to read.
    pub(crate) fn files(&self, template: &str) -> [(&'static str, Bytes); 2] {
        let relationship = if matches!(self.profile, "MINIMUM" | "BASIC WL") {
            "data"
        } else {
            "alternative"
        };
        let main = format!(
            "#include {template:?}\n#pdf.attach(\"factur-x.xml\", relationship: \"{relationship}\", mime-type: \"text/xml\", description: \"Factur-X invoice\")\n"
        );

        [
            ("factur-x.xml", Bytes::from_string(self.xml.clone())),
            (MAIN, Bytes::from_string(main)),
        ]
    }

    /// Declares the invoice in the metadata of `pdf`.
    ///
    /// Typst can't write these fields, so they arrive as an incremental update: a second metadata
    /// object and cross-reference section at the end of the file. Nothing Typst wrote moves.
    pub(crate) fn stamp(&self, mut pdf: Vec<u8>) -> laravel::Result<Vec<u8>> {
        let update = self
            .update(&pdf)
            .ok_or_else(|| laravel::Error::msg("Factur-X: Typst wrote a PDF this crate can't extend"))?;
        pdf.extend(update.into_bytes());

        Ok(pdf)
    }

    /// What to append to `pdf`, or `None` when it isn't laid out the way Typst 0.15 lays it out.
    fn update(&self, pdf: &[u8]) -> Option<String> {
        let start = find(pdf, b"<?xpacket begin")?;
        let end = start + find(&pdf[start..], b"<?xpacket end")?;
        let end = end + find(&pdf[end..], b"?>")? + 2;
        let metadata = std::str::from_utf8(&pdf[start..end]).ok()?;
        if !metadata.contains(SCHEMAS) || !metadata.contains("</rdf:RDF>") {
            return None;
        }
        let metadata = metadata
            .replacen(SCHEMAS, &format!("{SCHEMAS}{}", schema()), 1)
            .replacen("</rdf:RDF>", &format!("{}</rdf:RDF>", self.description()), 1);

        let object = &pdf[..pdf[..start].windows(6).rposition(|window| window == b" 0 obj")?];
        let digits = object.iter().rev().take_while(|byte| byte.is_ascii_digit()).count();
        let number = std::str::from_utf8(&object[object.len() - digits..]).ok()?;

        let trailer = std::str::from_utf8(&pdf[pdf.windows(7).rposition(|window| window == b"trailer")? + 7..]).ok()?;
        let (dictionary, rest) = trailer.split_once("startxref")?;
        let dictionary = dictionary.trim().strip_suffix(">>")?;
        let previous: usize = rest.split_whitespace().next()?.parse().ok()?;

        let object = format!(
            "\n{number} 0 obj\n<</Type/Metadata/Subtype/XML/Length {}>>\nstream\n{metadata}\nendstream\nendobj\n",
            metadata.len()
        );
        let at = pdf.len() + 1;
        let xref = pdf.len() + object.len();

        Some(format!(
            "{object}xref\n{number} 1\n{at:010} 00000 n \ntrailer\n{dictionary}/Prev {previous}>>\nstartxref\n{xref}\n%%EOF\n"
        ))
    }

    fn description(&self) -> String {
        format!(
            "<rdf:Description rdf:about=\"\" xmlns:fx=\"{NAMESPACE}\"><fx:DocumentType>INVOICE</fx:DocumentType>\
             <fx:DocumentFileName>factur-x.xml</fx:DocumentFileName><fx:Version>1.0</fx:Version>\
             <fx:ConformanceLevel>{}</fx:ConformanceLevel></rdf:Description>",
            self.profile
        )
    }
}

/// PDF/A wants every metadata field outside its own schemas described, so this describes the four above.
fn schema() -> String {
    let properties = [
        ("DocumentFileName", "The name of the embedded XML document"),
        ("DocumentType", "The type of the hybrid document in capital letters, e.g. INVOICE or ORDER"),
        ("Version", "The actual version of the standard applying to the embedded XML document"),
        ("ConformanceLevel", "The conformance level of the embedded XML document"),
    ]
    .map(|(name, description)| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><pdfaProperty:name>{name}</pdfaProperty:name>\
             <pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category>\
             <pdfaProperty:description>{description}</pdfaProperty:description></rdf:li>"
        )
    })
    .concat();

    format!(
        "<rdf:li rdf:parseType=\"Resource\"><pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema>\
         <pdfaSchema:namespaceURI>{NAMESPACE}</pdfaSchema:namespaceURI><pdfaSchema:prefix>fx</pdfaSchema:prefix>\
         <pdfaSchema:property><rdf:Seq>{properties}</rdf:Seq></pdfaSchema:property></rdf:li>"
    )
}

fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes.windows(needle.len()).position(|window| window == needle)
}
