//! Writing a canvist document back to the stored format (DRE-FORMAT-1).

use std::collections::HashMap;

use canvist::model::{Attrs, Block, BlockId, Content, Document, InlineText, Value};
use serde_json::{Map, Value as Json};

use crate::attrs::write_attrs;
use crate::contract::Contract;
use crate::document::StoredDocument;
use crate::marks::write_marks;
use crate::read::FORMAT_VERSION;
use crate::schema::{
    CODE_TEXT, DocumentSchema, FOOTNOTE, FOOTNOTES, KEPT_BLOCK, KEPT_INLINE, KEPT_NODE,
};
use crate::value::to_json;

/// Writes `document` as a stored document: its settings, then each section with its blocks,
/// each footnote's text where it is cited (DRE-FORMAT-1.1).
pub fn write_document_file(document: &StoredDocument) -> Json {
    let settings = &document.settings;
    let mut top = Map::new();
    top.insert("formatVersion".to_owned(), Json::from(FORMAT_VERSION));
    if let Some(template) = &settings.template {
        top.insert("template".to_owned(), Json::Object(template.clone()));
    }
    if let Some(language) = &settings.language {
        top.insert("language".to_owned(), Json::String(language.clone()));
    }
    if let Some(direction) = &settings.direction {
        top.insert("direction".to_owned(), Json::String(direction.clone()));
    }
    if let Some(values) = &settings.values {
        top.insert("values".to_owned(), Json::Object(values.clone()));
    }
    let writer = Writer {
        doc: &document.doc,
        schema: DocumentSchema::get(),
        contract: Contract::get(),
    };
    let sections = document
        .doc
        .children(None)
        .iter()
        .filter_map(|&id| writer.doc.block(id))
        .map(|section| writer.section(section))
        .collect();
    top.insert("sections".to_owned(), Json::Array(sections));
    Json::Object(top)
}

struct Writer<'a> {
    doc: &'a Document,
    schema: &'static DocumentSchema,
    contract: &'static Contract,
}

impl Writer<'_> {
    fn section(&self, section: &Block) -> Json {
        let mut map = Map::new();
        for key in ["id", "name", "editable", "header", "footer"] {
            if let Some(value) = section.attrs().get(key) {
                map.insert(key.to_owned(), to_json(value));
            }
        }
        let mut footnotes = HashMap::new();
        let mut blocks = Vec::new();
        for &child in section.children() {
            let Some(block) = self.doc.block(child) else {
                continue;
            };
            if self.name(block) == FOOTNOTES {
                for &text in block.children() {
                    if let Some(id) = self.doc.block(text).and_then(|text| text.attrs().get("id")) {
                        footnotes.insert(id.as_str().unwrap_or_default().to_owned(), text);
                    }
                }
            } else {
                blocks.push(block);
            }
        }
        // An empty section reads with one empty paragraph, and writes back empty.
        let empty = matches!(blocks.as_slice(), [only]
            if self.name(only) == "paragraph"
                && only.attrs().is_empty()
                && only.inline().is_some_and(InlineText::is_empty));
        let content = if empty {
            Vec::new()
        } else {
            blocks
                .iter()
                .map(|block| self.block(block, &footnotes))
                .collect()
        };
        map.insert("content".to_owned(), Json::Array(content));
        Json::Object(map)
    }

    fn block(&self, block: &Block, footnotes: &HashMap<String, BlockId>) -> Json {
        let name = self.name(block);
        if name == KEPT_BLOCK {
            return kept(block.attrs());
        }
        let mut node = self.node_head(name, block.attrs());
        let content: Vec<Json> = match block.content() {
            Content::Inline(text) => self.inline(text, footnotes),
            Content::Leaf => Vec::new(),
            Content::Blocks(children) => children
                .iter()
                .filter_map(|&child| self.doc.block(child))
                .flat_map(|child| self.child(child, footnotes))
                .collect(),
        };
        // A caption, which every table, figure and code block holds, is written with no content
        // when it has no text (DOCE-FORMAT-1.1).
        if !content.is_empty() {
            node.insert("content".to_owned(), Json::Array(content));
        }
        Json::Object(node)
    }

    /// A container's child: a code block's text is written as its text nodes.
    fn child(&self, child: &Block, footnotes: &HashMap<String, BlockId>) -> Vec<Json> {
        if self.name(child) == CODE_TEXT {
            return child
                .inline()
                .map(|text| self.inline(text, footnotes))
                .unwrap_or_default();
        }
        vec![self.block(child, footnotes)]
    }

    fn inline(&self, text: &InlineText, footnotes: &HashMap<String, BlockId>) -> Vec<Json> {
        text.runs()
            .map(|run| {
                let Some(embed) = run.embed else {
                    let mut node = Map::new();
                    node.insert("type".to_owned(), Json::String("text".to_owned()));
                    node.insert("text".to_owned(), Json::String(run.text.to_owned()));
                    insert_marks(&mut node, run.marks);
                    return Json::Object(node);
                };
                let name = self.schema.embed_name(embed.kind);
                if name == KEPT_INLINE {
                    return kept(&embed.attrs);
                }
                let mut node = self.node_head(name, &embed.attrs);
                if name == FOOTNOTE {
                    let text = embed
                        .attrs
                        .get("id")
                        .and_then(Value::as_str)
                        .and_then(|id| footnotes.get(id))
                        .and_then(|&id| self.doc.inline(id));
                    let content = text
                        .map(|text| self.inline(text, footnotes))
                        .unwrap_or_default();
                    if !content.is_empty() {
                        node.insert("content".to_owned(), Json::Array(content));
                    }
                }
                insert_marks(&mut node, run.marks);
                Json::Object(node)
            })
            .collect()
    }

    /// `{ type, attrs? }` of a node, its attributes in the contract's order.
    fn node_head(&self, name: &str, attrs: &Attrs) -> Map<String, Json> {
        let mut node = Map::new();
        node.insert("type".to_owned(), Json::String(name.to_owned()));
        let spec = self
            .contract
            .node(name)
            .map(|node| node.attrs.as_slice())
            .unwrap_or_default();
        if let Some(attrs) = write_attrs(spec, attrs) {
            node.insert("attrs".to_owned(), Json::Object(attrs));
        }
        node
    }

    fn name(&self, block: &Block) -> &'static str {
        self.schema.block_name(block.kind())
    }
}

fn insert_marks(node: &mut Map<String, Json>, marks: &canvist::model::MarkSet) {
    let marks = write_marks(marks);
    if !marks.is_empty() {
        node.insert("marks".to_owned(), Json::Array(marks));
    }
}

/// A kept node, written back exactly as it was stored (DOCE-FORMAT-1.5).
fn kept(attrs: &Attrs) -> Json {
    attrs
        .get(KEPT_NODE)
        .and_then(Value::as_str)
        .and_then(|stored| serde_json::from_str(stored).ok())
        .unwrap_or(Json::Null)
}
