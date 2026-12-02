use std::path::PathBuf;

use laravel::time::{SignedDuration, ZonedDateTime};
use typst::diag::{FileError, FileResult, PackageError, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_kit::files::{FileLoader, FileStore, FsRoot};
use typst_kit::fonts::{FontStore, embedded, scan};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};
use typst_render::RenderOptions;

use crate::factur_x::{self, Invoice};

/// What a template is rendered to.
pub(crate) enum Format {
    Pdf,
    Archival,
    Png,
    Invoice(Invoice),
}

/// What every render shares: the standard library and the fonts, both costly to build.
pub(crate) struct Engine {
    root: FsRoot,
    library: LazyHash<Library>,
    fonts: FontStore,
}

impl Engine {
    pub(crate) fn new(root: PathBuf) -> Self {
        let mut fonts = FontStore::new();
        fonts.extend(embedded());
        fonts.extend(scan(&root));

        Self {
            root: FsRoot::new(root),
            library: LazyHash::new(Library::default()),
            fonts,
        }
    }

    pub(crate) fn render(
        &self,
        main: &str,
        data: Vec<u8>,
        now: &ZonedDateTime,
        format: &Format,
    ) -> laravel::Result<Vec<u8>> {
        let mut stand_ins = vec![("data.cbor", Bytes::new(data))];
        let main = match format {
            Format::Invoice(invoice) => {
                stand_ins.extend(invoice.files(main));
                factur_x::MAIN
            }
            _ => main,
        };
        let main = VirtualPath::new(main).map_err(|error| laravel::Error::msg(format!("{main}: {error}")))?;
        let world = Page {
            engine: self,
            files: FileStore::new(Files {
                root: &self.root,
                stand_ins,
            }),
            main: FileId::new(RootedPath::new(VirtualRoot::Project, main)),
            now,
        };

        let compiled = typst::compile::<PagedDocument>(&world);
        for warning in &compiled.warnings {
            tracing::warn!("{}", world.describe(warning));
        }
        let rendered = compiled
            .output
            .map_err(|errors| world.report(&errors))
            .and_then(|document| world.export(&document, format));

        // Typst's global cache only shrinks on eviction, and an entry's age counts every render in the process.
        // shortcut: 30 keeps about 25 templates in rotation warm, raise it for an application with more.
        typst::comemo::evict(30);

        rendered
    }
}

/// The project directory, with the files of this render standing in for any file of their name.
struct Files<'a> {
    root: &'a FsRoot,
    stand_ins: Vec<(&'static str, Bytes)>,
}

impl FileLoader for Files<'_> {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        if let VirtualRoot::Package(_) = id.root() {
            return Err(FileError::Package(PackageError::Other(Some(
                "packages are not supported".into(),
            ))));
        }
        let stand_in = self
            .stand_ins
            .iter()
            .find(|(name, _)| id.vpath().file_name() == Some(name));

        stand_in.map_or_else(|| self.root.load(id.vpath()), |(_, bytes)| Ok(bytes.clone()))
    }
}

/// One render.
///
/// The library stays the same from render to render and the data arrives as a file, because Typst
/// keys its cache on the library: data passed through `sys.inputs` would change it every time.
struct Page<'a> {
    engine: &'a Engine,
    files: FileStore<Files<'a>>,
    main: FileId,
    now: &'a ZonedDateTime,
}

impl Page<'_> {
    fn export(&self, document: &PagedDocument, format: &Format) -> laravel::Result<Vec<u8>> {
        let standards = match format {
            Format::Png => {
                return Ok(typst_render::render(&document.pages()[0], &RenderOptions::default()).encode_png()?);
            }
            Format::Pdf => PdfStandards::default(),
            Format::Archival | Format::Invoice(_) => PdfStandards::new(&[PdfStandard::A_3b])
                .map_err(|error| laravel::Error::msg(error.message().as_str()))?,
        };
        let options = PdfOptions {
            standards,
            timestamp: self.timestamp(),
            ..PdfOptions::default()
        };
        let pdf = typst_pdf::pdf(document, &options).map_err(|errors| self.report(&errors))?;

        match format {
            Format::Invoice(invoice) => invoice.stamp(pdf),
            _ => Ok(pdf),
        }
    }

    fn timestamp(&self) -> Option<Timestamp> {
        let now = self.now;
        let at = |part: i8| u8::try_from(part).ok();

        Datetime::from_ymd_hms(
            now.year().into(),
            at(now.month())?,
            at(now.day())?,
            at(now.hour())?,
            at(now.minute())?,
            at(now.second())?,
        )
        .map(Timestamp::new_utc)
    }

    fn report(&self, errors: &[SourceDiagnostic]) -> laravel::Error {
        let lines: Vec<_> = errors.iter().map(|error| self.describe(error)).collect();

        laravel::Error::msg(lines.join("\n"))
    }

    /// `file:line:column: message` and Typst's hints, without the location when the diagnostic has none.
    fn describe(&self, diagnostic: &SourceDiagnostic) -> String {
        let location = diagnostic.span.id().and_then(|id| {
            let start = self.range(diagnostic.span)?.start;
            let (line, column) = self.source(id).ok()?.lines().byte_to_line_column(start)?;

            Some(format!(
                "{}:{}:{}: ",
                id.vpath().get_without_slash(),
                line + 1,
                column + 1
            ))
        });
        let hints = diagnostic.hints.iter().map(|hint| format!("\n  hint: {}", hint.v));

        format!(
            "{}{}{}",
            location.unwrap_or_default(),
            diagnostic.message,
            hints.collect::<String>()
        )
    }
}

impl World for Page<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.engine.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.engine.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.engine.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let offset = SignedDuration::try_from_secs_f64(offset.map_or(0.0, |offset| offset.seconds())).ok()?;
        let now = self.now.checked_add(offset).ok()?;

        Datetime::from_ymd(
            now.year().into(),
            now.month().try_into().ok()?,
            now.day().try_into().ok()?,
        )
    }
}
