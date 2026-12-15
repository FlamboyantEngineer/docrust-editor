//! A read-only preview of a document as one continuous sheet per section.
//!
//! This is a lab stand-in until pagination (phase 2) and the paged view (phase 3) exist: it
//! shows what the reader made of a stored document, block by block, with egui's own text
//! layout. Footnotes are numbered per section and listed at its end.

use std::collections::HashMap;

use docrust_model::canvist::model::{Block, BlockId, Document, InlineText, MarkSet, Value};
use docrust_model::schema::{
    CAPTION, CODE_TEXT, FOOTNOTE, FOOTNOTE_TEXT, FOOTNOTES, INSTANCES, KEPT_BLOCK, KEPT_INLINE,
};
use docrust_model::{DocumentSchema, StoredDocument};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, CornerRadius, Frame, Label, Margin, RichText, Stroke, Ui, Vec2};
use rusty_components::Theme;
use rusty_components::theme::Weight;

/// The width of the sheet, an A4 page's 595 pt at one pixel per point.
const SHEET_WIDTH: f32 = 595.0;
/// The sheet's margin, 48 pt.
const SHEET_MARGIN: i8 = 48;

/// Draws `document` read-only.
pub fn show(ui: &mut Ui, document: &StoredDocument) {
    let theme = Theme::of(ui);
    let mut draw = Draw {
        doc: &document.doc,
        schema: DocumentSchema::get(),
        theme,
        values: document.settings.values.as_ref(),
        footnote_numbers: HashMap::new(),
    };
    for &section in document.doc.children(None) {
        draw.section(ui, section);
        ui.add_space(24.0);
    }
}

struct Draw<'a> {
    doc: &'a Document,
    schema: &'static DocumentSchema,
    theme: Theme,
    values: Option<&'a serde_json::Map<String, serde_json::Value>>,
    /// The number each footnote of the current section shows, by footnote id.
    footnote_numbers: HashMap<String, usize>,
}

impl Draw<'_> {
    fn name(&self, block: &Block) -> &'static str {
        self.schema.block_name(block.kind())
    }

    fn section(&mut self, ui: &mut Ui, id: BlockId) {
        let Some(section) = self.doc.block(id) else {
            return;
        };
        self.footnote_numbers.clear();
        let label = section
            .attrs()
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Unnamed section")
            .to_owned();
        let locked = section.attrs().get("editable").and_then(Value::as_bool) == Some(false);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(label)
                    .font(
                        self.theme
                            .font(self.theme.tokens.font_size_sm, Weight::Medium),
                    )
                    .color(self.theme.muted()),
            );
            if locked {
                ui.add(rusty_components::Badge::new("Locked").size(rusty_components::Size::Sm));
            }
        });
        ui.add_space(6.0);
        Frame::new()
            .fill(self.theme.canvas())
            .stroke(Stroke::new(1.0, self.theme.border()))
            .corner_radius(CornerRadius::same(2))
            .inner_margin(Margin::same(SHEET_MARGIN))
            .show(ui, |ui| {
                ui.set_width(SHEET_WIDTH - f32::from(SHEET_MARGIN) * 2.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let children = section.children().to_vec();
                for child in children {
                    self.block(ui, child);
                }
            });
    }

    fn blocks(&mut self, ui: &mut Ui, children: &[BlockId]) {
        for &child in children {
            self.block(ui, child);
        }
    }

    fn block(&mut self, ui: &mut Ui, id: BlockId) {
        let Some(block) = self.doc.block(id) else {
            return;
        };
        let name = self.name(block);
        let size = self.theme.tokens.font_size;
        match name {
            "paragraph" => {
                let job = self.inline_job(block, size, Weight::Regular, self.theme.text());
                ui.add(Label::new(job).wrap());
            }
            "heading" => {
                let level = block
                    .attrs()
                    .get("level")
                    .and_then(Value::as_int)
                    .unwrap_or(1);
                let tokens = self.theme.tokens;
                let size = match level {
                    1 => tokens.font_size_xl * 1.35,
                    2 => tokens.font_size_xl,
                    3 => tokens.font_size_lg,
                    _ => tokens.font_size,
                };
                ui.add_space(4.0);
                let job = self.inline_job(block, size, Weight::Strong, self.theme.text());
                ui.add(Label::new(job).wrap());
            }
            "blockquote" => {
                let children = block.children().to_vec();
                self.indented(ui, Some(self.theme.border_strong()), |draw, ui| {
                    draw.blocks(ui, &children);
                });
            }
            "bulletList" | "orderedList" => self.list(ui, block),
            "codeBlock" => self.code_block(ui, block),
            "table" => self.table(ui, block),
            "figure" => self.figure(ui, block),
            "columns" => self.columns(ui, block),
            "linkedCode" => {
                let code = block
                    .attrs()
                    .get("code")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let url = block
                    .attrs()
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                self.code_frame(ui, code, Some(url));
            }
            "mathBlock" => {
                let source = block
                    .attrs()
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(source)
                            .font(self.theme.mono(size))
                            .color(self.theme.text()),
                    );
                });
            }
            "pageBreak" => self.marker_rule(ui, "Page break"),
            "rule" => {
                ui.separator();
            }
            "contents" => {
                let kind = block
                    .attrs()
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("headings");
                self.placeholder(ui, &format!("List of contents ({kind})"));
            }
            "script" | "templateBlock" | "embed" => {
                let label = match name {
                    "script" => "Script output",
                    "templateBlock" => "Template block",
                    _ => "Embed",
                };
                let children = block.children().to_vec();
                self.boxed(ui, label, |draw, ui| draw.blocks(ui, &children));
            }
            FOOTNOTES => self.footnotes(ui, block),
            KEPT_BLOCK => self.placeholder(ui, "Kept node the schema does not know"),
            _ => self.placeholder(ui, name),
        }
    }

    fn list(&mut self, ui: &mut Ui, list: &Block) {
        let ordered = self.name(list) == "orderedList";
        let start = list
            .attrs()
            .get("start")
            .and_then(Value::as_int)
            .unwrap_or(1);
        let items = list.children().to_vec();
        for (index, item) in (0_i64..).zip(items) {
            let Some(block) = self.doc.block(item) else {
                continue;
            };
            let marker = match block.attrs().get("checked").and_then(Value::as_bool) {
                Some(true) => "☑".to_owned(),
                Some(false) => "☐".to_owned(),
                None if ordered => format!("{}.", start + index),
                None => "•".to_owned(),
            };
            let children = block.children().to_vec();
            ui.horizontal_top(|ui| {
                ui.add_sized(
                    Vec2::new(24.0, 0.0),
                    Label::new(RichText::new(marker).color(self.theme.muted())),
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.blocks(ui, &children);
                });
            });
        }
    }

    fn code_block(&mut self, ui: &mut Ui, block: &Block) {
        let code = block
            .children()
            .iter()
            .filter_map(|&child| self.doc.block(child))
            .find(|child| self.name(child) == CODE_TEXT)
            .and_then(Block::inline)
            .map(|text| text.as_str().to_owned())
            .unwrap_or_default();
        self.caption(ui, block, "Code");
        self.code_frame(ui, &code, None);
    }

    fn code_frame(&self, ui: &mut Ui, code: &str, source: Option<&str>) {
        Frame::new()
            .fill(self.theme.raised())
            .stroke(Stroke::new(1.0, self.theme.border()))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(source) = source {
                    ui.label(RichText::new(source).small().color(self.theme.muted()));
                }
                ui.add(
                    Label::new(
                        RichText::new(code)
                            .font(self.theme.mono(self.theme.tokens.font_size_sm))
                            .color(self.theme.text()),
                    )
                    .wrap(),
                );
            });
    }

    /// A table, row by row: each cell as wide as the columns it spans, each row as tall as its
    /// tallest cell, with a border round every cell and header cells shaded.
    fn table(&mut self, ui: &mut Ui, table: &Block) {
        self.caption(ui, table, "Table");
        let rows: Vec<Vec<(BlockId, bool, usize)>> = table
            .children()
            .iter()
            .filter_map(|&row| self.doc.block(row))
            .filter(|row| self.name(row) == "tableRow")
            .map(|row| {
                row.children()
                    .iter()
                    .filter_map(|&cell| self.doc.block(cell))
                    .map(|cell| {
                        let span = cell
                            .attrs()
                            .get("colspan")
                            .and_then(Value::as_int)
                            .unwrap_or(1);
                        (
                            cell.id(),
                            self.name(cell) == "tableHeader",
                            usize::try_from(span.max(1)).unwrap_or(1),
                        )
                    })
                    .collect()
            })
            .collect();
        let columns = rows
            .iter()
            .map(|row| row.iter().map(|(_, _, span)| span).sum::<usize>())
            .max()
            .unwrap_or(1)
            .max(1);
        let column = ui.available_width() / columns as f32;
        let border = Stroke::new(1.0, self.theme.border_strong());
        let padding = 6.0;
        for row in rows {
            let backgrounds: Vec<_> = row
                .iter()
                .map(|_| ui.painter().add(egui::Shape::Noop))
                .collect();
            let response = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let mut cells = Vec::new();
                for (cell, _, span) in &row {
                    let width = column * *span as f32;
                    let inner = ui.vertical(|ui| {
                        ui.add_space(padding);
                        ui.horizontal_top(|ui| {
                            ui.add_space(padding);
                            ui.vertical(|ui| {
                                ui.set_width(width - padding * 2.0);
                                ui.spacing_mut().item_spacing.y = 4.0;
                                let children = self
                                    .doc
                                    .block(*cell)
                                    .map(|cell| cell.children().to_vec())
                                    .unwrap_or_default();
                                self.blocks(ui, &children);
                            });
                            ui.add_space(padding);
                        });
                        ui.add_space(padding);
                    });
                    cells.push(inner.response.rect.left());
                }
                cells
            });
            let row_rect = response.response.rect;
            let mut edges = response.inner;
            edges.push(row_rect.right());
            for ((index, (_, header, _)), background) in row.iter().enumerate().zip(backgrounds) {
                let rect = egui::Rect::from_x_y_ranges(
                    edges[index]..=edges[index + 1],
                    row_rect.y_range(),
                );
                if *header {
                    ui.painter().set(
                        background,
                        egui::Shape::rect_filled(rect, 0.0, self.theme.surface()),
                    );
                }
                ui.painter()
                    .rect_stroke(rect, 0.0, border, egui::StrokeKind::Middle);
            }
            ui.add_space(-ui.spacing().item_spacing.y);
        }
        ui.add_space(ui.spacing().item_spacing.y);
    }

    fn figure(&mut self, ui: &mut Ui, figure: &Block) {
        let attrs = figure.attrs();
        let width = attrs.get("width").map_or(320.0, number);
        let height = attrs.get("height").map_or(180.0, number);
        let alt = attrs.get("alt").and_then(Value::as_str).unwrap_or("Figure");
        let room = ui.available_width();
        let scale = (room / width).min(1.0);
        ui.vertical_centered(|ui| {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(width, height) * scale, egui::Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                self.theme.raised(),
                Stroke::new(1.0, self.theme.border()),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{alt}\n{width:.0} × {height:.0} px"),
                self.theme
                    .font(self.theme.tokens.font_size_sm, Weight::Regular),
                self.theme.muted(),
            );
        });
        self.caption(ui, figure, "Figure");
    }

    fn columns(&mut self, ui: &mut Ui, columns: &Block) {
        let children = columns.children().to_vec();
        let count = children.len().max(1);
        let gap = 16.0;
        let width = (ui.available_width() - gap * (count - 1) as f32) / count as f32;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for column in children {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    let blocks = self
                        .doc
                        .block(column)
                        .map(|column| column.children().to_vec())
                        .unwrap_or_default();
                    self.blocks(ui, &blocks);
                });
            }
        });
    }

    /// A table's, figure's or code block's caption, when it has text or is enabled.
    fn caption(&mut self, ui: &mut Ui, holder: &Block, kind: &str) {
        let Some(caption) = holder
            .children()
            .iter()
            .filter_map(|&child| self.doc.block(child))
            .find(|child| self.name(child) == CAPTION)
        else {
            return;
        };
        if caption.inline().is_some_and(InlineText::is_empty) {
            return;
        }
        let mut job = LayoutJob::default();
        let font = self
            .theme
            .font(self.theme.tokens.font_size_sm, Weight::Strong);
        job.append(
            &format!("{kind}: "),
            0.0,
            format_of(font, self.theme.muted()),
        );
        self.append_inline(
            &mut job,
            caption,
            self.theme.tokens.font_size_sm,
            Weight::Regular,
            self.theme.muted(),
        );
        ui.add(Label::new(job).wrap());
    }

    fn footnotes(&mut self, ui: &mut Ui, footnotes: &Block) {
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(120.0, 1.0), egui::Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1.0, self.theme.border_strong()),
        );
        let size = self.theme.tokens.font_size_sm;
        for &text in footnotes.children() {
            let Some(block) = self.doc.block(text) else {
                continue;
            };
            debug_assert_eq!(self.name(block), FOOTNOTE_TEXT);
            let id = block
                .attrs()
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let number = self.footnote_numbers.get(id).copied().unwrap_or_default();
            let mut job = LayoutJob::default();
            let font = self.theme.font(size, Weight::Regular);
            job.append(
                &format!("{number}  "),
                0.0,
                format_of(font, self.theme.muted()),
            );
            self.append_inline(&mut job, block, size, Weight::Regular, self.theme.text());
            ui.add(Label::new(job).wrap());
        }
    }

    fn indented(
        &mut self,
        ui: &mut Ui,
        rule: Option<Color32>,
        content: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let response = ui.horizontal_top(|ui| {
            ui.add_space(14.0);
            ui.vertical(|ui| content(self, ui));
        });
        if let Some(color) = rule {
            let rect = response.response.rect;
            ui.painter()
                .vline(rect.left() + 3.0, rect.y_range(), Stroke::new(3.0, color));
        }
    }

    fn boxed(&mut self, ui: &mut Ui, label: &str, content: impl FnOnce(&mut Self, &mut Ui)) {
        Frame::new()
            .stroke(Stroke::new(1.0, self.theme.border()))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(label).small().color(self.theme.muted()));
                content(self, ui);
            });
    }

    fn placeholder(&self, ui: &mut Ui, label: &str) {
        Frame::new()
            .fill(self.theme.raised())
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(label).color(self.theme.muted()));
            });
    }

    fn marker_rule(&self, ui: &mut Ui, label: &str) {
        ui.horizontal(|ui| {
            let muted = self.theme.muted();
            let rule = |ui: &mut Ui| {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width().min(200.0), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.center().y,
                    Stroke::new(1.0, self.theme.border_strong()),
                );
            };
            rule(ui);
            ui.label(RichText::new(label).small().color(muted));
            rule(ui);
        });
    }

    fn inline_job(
        &mut self,
        block: &Block,
        size: f32,
        weight: Weight,
        color: Color32,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        self.append_inline(&mut job, block, size, weight, color);
        job
    }

    fn append_inline(
        &mut self,
        job: &mut LayoutJob,
        block: &Block,
        size: f32,
        weight: Weight,
        color: Color32,
    ) {
        let Some(text) = block.inline() else {
            return;
        };
        if text.is_empty() {
            job.append(" ", 0.0, format_of(self.theme.font(size, weight), color));
            return;
        }
        for run in text.runs() {
            let mut format = self.marked(run.marks, size, weight, color);
            let Some(embed) = run.embed else {
                job.append(run.text, 0.0, format);
                continue;
            };
            let attrs = &embed.attrs;
            let text_of = |key: &str| {
                attrs
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let shown = match self.schema.embed_name(embed.kind) {
                "lineBreak" => "\n".to_owned(),
                "mention" => format!("@{}", text_of("label")),
                "variable" => {
                    let key = text_of("key");
                    self.values
                        .and_then(|values| values.get(&key))
                        .and_then(serde_json::Value::as_str)
                        .map_or_else(|| format!("{{{key}}}"), str::to_owned)
                }
                "math" => {
                    format.font_id = self.theme.mono(size);
                    text_of("source")
                }
                "image" => format!("[{}]", text_of("alt")),
                "signature" => format!("✍ {}", text_of("label")),
                "abbreviation" => {
                    let display = text_of("display");
                    if display.is_empty() {
                        text_of("abbreviation")
                    } else {
                        display
                    }
                }
                FOOTNOTE => {
                    let id = text_of("id");
                    let next = self.footnote_numbers.len() + 1;
                    let number = *self.footnote_numbers.entry(id).or_insert(next);
                    format.font_id.size = size * 0.7;
                    format.valign = Align::TOP;
                    format.color = self.theme.accent_ink();
                    number.to_string()
                }
                KEPT_INLINE => "⧉".to_owned(),
                other => format!("[{other}]"),
            };
            job.append(&shown, 0.0, format);
        }
    }

    /// The text format of a run with `marks`.
    fn marked(&self, marks: &MarkSet, size: f32, weight: Weight, color: Color32) -> TextFormat {
        let theme = &self.theme;
        let mut weight = weight;
        let mut format = format_of(theme.font(size, weight), color);
        for mark in marks.as_slice() {
            let count = mark
                .attrs
                .get(INSTANCES)
                .and_then(Value::as_array)
                .map_or(1, <[Value]>::len);
            match self.schema.mark_name(mark.kind) {
                "bold" => weight = Weight::Strong,
                "italic" => format.italics = true,
                "underline" => format.underline = Stroke::new(1.0, color),
                "strike" => format.strikethrough = Stroke::new(1.0, color),
                "code" => {
                    format.font_id = theme.mono(size * 0.92);
                    format.background = theme.raised();
                }
                "link" | "reference" => {
                    format.color = theme.accent_ink();
                    format.underline = Stroke::new(1.0, theme.accent_ink());
                }
                "superscript" | "subscript" => {
                    format.font_id.size = size * 0.7;
                    format.valign = if self.schema.mark_name(mark.kind) == "superscript" {
                        Align::TOP
                    } else {
                        Align::BOTTOM
                    };
                }
                "comment" => {
                    // Each overlapping comment deepens the highlight.
                    format.background =
                        theme.tint(theme.tokens.highlight.color(), 0.5 + 0.25 * count as f32);
                }
                "insertion" => {
                    format.color = theme.tokens.success.color();
                    format.underline = Stroke::new(1.0, theme.tokens.success.color());
                }
                "deletion" => {
                    format.color = theme.tokens.danger.color();
                    format.strikethrough = Stroke::new(1.0, theme.tokens.danger.color());
                }
                "formatChange" => format.underline = Stroke::new(1.0, theme.tokens.warning.color()),
                _ => {}
            }
        }
        if weight != Weight::Regular
            && !matches!(format.font_id.family, egui::FontFamily::Monospace)
        {
            format.font_id = theme.font(format.font_id.size, weight);
        }
        format
    }
}

fn number(value: &Value) -> f32 {
    match value {
        Value::Int(number) => *number as f32,
        Value::Float(number) => *number as f32,
        _ => 0.0,
    }
}

fn format_of(font_id: egui::FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id,
        color,
        ..TextFormat::default()
    }
}
