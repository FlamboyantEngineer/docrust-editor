//! The lab window: a bar to pick the document, the view, the stylesheet and the theme, over the
//! reader lab (specs/LABS.md).

use docrust_model::{ReadDocument, Unknown, read_document_file, write_document_file};
use egui::{CentralPanel, Frame, Margin, Panel, RichText, ScrollArea, ThemePreference, Ui};
use rusty_components::theme::Weight;
use rusty_components::{Badge, Flavor, SegmentedChoice, Select, Size, StatusBar, Theme, Tone};

use crate::fixtures::DOCUMENTS;
use crate::preview;

/// What the reader lab shows of the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The document as read, drawn block by block.
    #[default]
    Preview,
    /// The stored document the writer writes back.
    Stored,
}

/// How the labs open: which document and view, theme and stylesheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// The regression document shown first, by file name.
    pub document: String,
    /// The view shown first.
    pub view: View,
    /// Light, dark, or the system's.
    pub theme: ThemePreference,
    /// The ui-components stylesheet the tokens come from.
    pub flavor: Flavor,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            document: "long-mixed".to_owned(),
            view: View::Preview,
            theme: ThemePreference::Light,
            flavor: Flavor::Reference,
        }
    }
}

impl Options {
    /// Reads `[--doc <name>] [--view preview|stored] [--theme light|dark|system]
    /// [--flavor reference|shadcn]`; anything else is ignored.
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            let mut value = || args.next();
            match arg.as_str() {
                "--doc" => {
                    if let Some(name) =
                        value().filter(|name| DOCUMENTS.iter().any(|(n, _)| n == name))
                    {
                        options.document = name;
                    }
                }
                "--view" => {
                    options.view = match value().as_deref() {
                        Some("stored") => View::Stored,
                        _ => View::Preview,
                    };
                }
                "--theme" => {
                    options.theme = match value().as_deref() {
                        Some("dark") => ThemePreference::Dark,
                        Some("system") => ThemePreference::System,
                        _ => ThemePreference::Light,
                    };
                }
                "--flavor" => {
                    options.flavor = match value().as_deref() {
                        Some("shadcn") => Flavor::Shadcn,
                        _ => Flavor::Reference,
                    };
                }
                _ => {}
            }
        }
        options
    }
}

/// One document as the lab read it.
pub struct Loaded {
    /// The file name.
    pub name: String,
    /// The read, or why it failed.
    pub read: Result<ReadDocument, String>,
    /// The stored document written back, pretty-printed.
    pub written: String,
    /// Whether it writes back to the same JSON it was read from.
    pub unchanged: bool,
}

impl Loaded {
    /// Reads the regression document `name` strictly and writes it back.
    pub fn new(name: &str) -> Self {
        let source = DOCUMENTS
            .iter()
            .find(|(n, _)| *n == name)
            .map_or("null", |(_, source)| *source);
        let stored: serde_json::Value = serde_json::from_str(source).unwrap_or_default();
        let read = read_document_file(&stored, Unknown::Throw).map_err(|error| error.to_string());
        let (written, unchanged) = match &read {
            Ok(read) => {
                let written = write_document_file(&read.document);
                let unchanged = written == stored;
                (
                    serde_json::to_string_pretty(&written).unwrap_or_default(),
                    unchanged,
                )
            }
            Err(_) => (String::new(), false),
        };
        Self {
            name: name.to_owned(),
            read,
            written,
            unchanged,
        }
    }
}

/// The labs as an eframe app.
pub struct LabApp {
    options: Options,
    loaded: Loaded,
}

impl LabApp {
    /// Installs the theme in `ctx` and opens the reader lab.
    pub fn new(ctx: &egui::Context, options: Options) -> Self {
        rusty_components::theme::install(ctx, options.flavor);
        ctx.set_theme(options.theme);
        let loaded = Loaded::new(&options.document);
        Self { options, loaded }
    }

    fn bar(&mut self, ui: &mut Ui) {
        let theme = Theme::of(ui);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("docrust-editor")
                    .font(theme.font(theme.tokens.font_size, Weight::Strong))
                    .color(theme.text()),
            );
            ui.label(RichText::new("Reader lab").color(theme.muted()));
            ui.add_space(12.0);
            let mut document = self.options.document.clone();
            if ui
                .add(
                    Select::new(
                        &mut document,
                        DOCUMENTS
                            .iter()
                            .map(|(name, _)| ((*name).to_owned(), *name)),
                    )
                    .size(Size::Sm)
                    .width(240.0),
                )
                .changed()
            {
                self.loaded = Loaded::new(&document);
                self.options.document = document;
            }
            ui.add(
                SegmentedChoice::new(
                    &mut self.options.view,
                    [(View::Preview, "Preview"), (View::Stored, "Stored JSON")],
                )
                .size(Size::Sm),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut preference = self.options.theme;
                if ui
                    .add(
                        SegmentedChoice::new(
                            &mut preference,
                            [
                                (ThemePreference::Light, "Light"),
                                (ThemePreference::Dark, "Dark"),
                                (ThemePreference::System, "System"),
                            ],
                        )
                        .size(Size::Sm),
                    )
                    .changed()
                {
                    self.options.theme = preference;
                    ui.ctx().set_theme(preference);
                }
                let mut flavor = self.options.flavor;
                if ui
                    .add(
                        SegmentedChoice::new(
                            &mut flavor,
                            Flavor::ALL.map(|flavor| (flavor, flavor.name())),
                        )
                        .size(Size::Sm),
                    )
                    .changed()
                {
                    self.options.flavor = flavor;
                    rusty_components::theme::install(ui.ctx(), flavor);
                }
            });
        });
    }

    fn status(&self, ui: &mut Ui) {
        let theme = Theme::of(ui);
        StatusBar::new("reader").show(ui, |bar| {
            bar.leading(|ui| match &self.loaded.read {
                Ok(read) => {
                    let doc = &read.document.doc;
                    let sections = doc.children(None).len();
                    let footnotes = doc
                        .text_blocks()
                        .filter(|block| {
                            docrust_model::DocumentSchema::get().block_name(block.kind())
                                == docrust_model::schema::FOOTNOTE_TEXT
                        })
                        .count();
                    ui.label(
                        RichText::new(format!(
                            "{} · {sections} sections · {} blocks · {footnotes} footnotes",
                            self.loaded.name,
                            doc.block_count(),
                        ))
                        .color(theme.muted()),
                    );
                    let (text, tone) = if self.loaded.unchanged {
                        ("Writes back unchanged", Tone::Success)
                    } else {
                        ("Writes back changed", Tone::Danger)
                    };
                    ui.add(Badge::new(text).tone(tone).size(Size::Sm));
                }
                Err(error) => {
                    ui.add(
                        Badge::new(format!("Not read: {error}"))
                            .tone(Tone::Danger)
                            .size(Size::Sm),
                    );
                }
            });
        });
    }
}

impl eframe::App for LabApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl LabApp {
    /// Draws the lab: its bar, the document and the status bar.
    pub fn show(&mut self, ui: &mut Ui) {
        let theme = Theme::of(ui);
        Panel::top("bar")
            .frame(
                Frame::new()
                    .fill(theme.surface())
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| self.bar(ui));
        Panel::bottom("status")
            .frame(
                Frame::new()
                    .fill(theme.surface())
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| self.status(ui));
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme.canvas())
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    match (&self.loaded.read, self.options.view) {
                        (Ok(read), View::Preview) => {
                            ui.vertical_centered(|ui| {
                                ui.set_max_width(640.0);
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    preview::show(ui, &read.document);
                                });
                            });
                        }
                        (Ok(_), View::Stored) => {
                            ui.label(
                                RichText::new(&self.loaded.written)
                                    .font(theme.mono(theme.tokens.font_size_sm))
                                    .color(theme.text()),
                            );
                        }
                        (Err(error), _) => {
                            ui.label(RichText::new(error).color(theme.muted()));
                        }
                    }
                });
            });
    }
}
