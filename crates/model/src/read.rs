//! Reading a stored document into a canvist document (DRE-FORMAT-1).

use std::collections::HashSet;

use canvist::model::{
    Attrs, BlockId, BlockTree, BlockTypeId, Document, Embed, InlineText, MarkSet, Value,
};
use serde_json::{Map, Value as Json};

use crate::attrs::{missing_required, read_attrs};
use crate::contract::Contract;
use crate::document::{DocumentSettings, StoredDocument};
use crate::marks::read_marks;
use crate::problems::{FormatError, Path, Problem, Report, Unknown, fatal};
use crate::schema::{
    CAPTION, CODE_TEXT, DocumentSchema, FOOTNOTE, FOOTNOTE_TEXT, FOOTNOTES, KEPT_BLOCK,
    KEPT_INLINE, KEPT_NODE, SECTION, Shape, shape_of,
};

/// The format version this library reads and writes.
pub const FORMAT_VERSION: i64 = 1;

/// The keys a stored document's top level may hold.
const TOP_KEYS: &[&str] = &[
    "formatVersion",
    "template",
    "language",
    "direction",
    "values",
    "sections",
];
/// The keys a stored section may hold.
const SECTION_KEYS: &[&str] = &["id", "name", "editable", "header", "footer", "content"];
/// The keys a stored node may hold.
const NODE_KEYS: &[&str] = &["type", "attrs", "content", "text", "marks"];
/// The types whose first stored child is their caption.
const CAPTIONED: &[&str] = &["table", "figure", "codeBlock"];

/// A stored document read for the editor, and what a lenient read left out or kept whole.
#[derive(Debug)]
pub struct ReadDocument {
    /// The document.
    pub document: StoredDocument,
    /// What could not be read, in the order it was met; empty under [`Unknown::Throw`].
    pub problems: Vec<Problem>,
}

/// Reads a parsed stored document under `policy` (DRE-FORMAT-1.1 to 1.5).
///
/// # Errors
/// A [`FormatError`] naming the first problem under [`Unknown::Throw`]; under every policy, for
/// a value that is no record holding a list of `sections`, holds another `formatVersion`, or
/// has no section that can be read.
pub fn read_document_file(file: &Json, policy: Unknown) -> Result<ReadDocument, FormatError> {
    let Json::Object(top) = file else {
        return Err(fatal("document", "a stored document is a record"));
    };
    if top.get("formatVersion").and_then(Json::as_i64) != Some(FORMAT_VERSION) {
        return Err(fatal(
            "formatVersion",
            format!("a stored document has formatVersion {FORMAT_VERSION}"),
        ));
    }
    let Some(Json::Array(sections)) = top.get("sections") else {
        return Err(fatal(
            "sections",
            "a stored document holds a list of sections",
        ));
    };
    let mut reader = Reader::new(policy, file);
    let settings = reader.settings(top)?;
    let mut trees = Vec::with_capacity(sections.len());
    for (index, section) in sections.iter().enumerate() {
        if let Some(tree) = reader.section(section, &Path::top("sections").index(index))? {
            trees.push(tree);
        }
    }
    if trees.is_empty() {
        return Err(fatal(
            "sections",
            "a stored document has a section that can be read",
        ));
    }
    let mut doc = reader.doc;
    let mut transaction = doc.transaction();
    transaction
        .insert_blocks(None, 0, trees)
        .map_err(|error| fatal("sections", error.to_string()))?;
    // Reading is no edit: nothing undoes it, so its commit is not kept.
    let _read = transaction.commit();
    Ok(ReadDocument {
        document: StoredDocument { settings, doc },
        problems: reader.report.problems,
    })
}

/// The state of one read.
struct Reader {
    doc: Document,
    schema: &'static DocumentSchema,
    contract: &'static Contract,
    report: Report,
    /// Every footnote id the file holds, so a new one is free (DOCE-FORMAT-1.2).
    stored_footnote_ids: HashSet<String>,
    /// The footnote ids read so far.
    footnote_ids: HashSet<String>,
}

/// One footnote's text, read where its marker stands.
struct FootnoteText {
    id: String,
    text: InlineText,
}

impl Reader {
    fn new(policy: Unknown, file: &Json) -> Self {
        let schema = DocumentSchema::get();
        let mut stored_footnote_ids = HashSet::new();
        collect_footnote_ids(file, &mut stored_footnote_ids);
        Self {
            doc: Document::empty(schema.schema().clone(), 1),
            schema,
            contract: Contract::get(),
            report: Report::new(policy),
            stored_footnote_ids,
            footnote_ids: HashSet::new(),
        }
    }

    fn id(&mut self) -> Result<BlockId, FormatError> {
        self.doc
            .allocate_id()
            .map_err(|error| fatal("document", error.to_string()))
    }

    /// The document's own settings (DOCE-FORMAT-1.7); one of the wrong kind is left out.
    fn settings(&mut self, top: &Map<String, Json>) -> Result<DocumentSettings, FormatError> {
        let mut settings = DocumentSettings::default();
        for (key, value) in top {
            let path = Path::top(key);
            match key.as_str() {
                "formatVersion" | "sections" => {}
                "template" => match value {
                    Json::Object(pin) if pin.get("id").is_some_and(Json::is_string) => {
                        settings.template = Some(pin.clone());
                    }
                    _ => self.report.drop(&path, "template is no template pin")?,
                },
                "language" => match value {
                    Json::String(language) => settings.language = Some(language.clone()),
                    _ => self.report.drop(&path, "language is no text")?,
                },
                "direction" => match value.as_str() {
                    Some(direction @ ("ltr" | "rtl")) => {
                        settings.direction = Some(direction.to_owned());
                    }
                    _ => self
                        .report
                        .drop(&path, "direction is neither ltr nor rtl")?,
                },
                "values" => match value {
                    Json::Object(values) if values.values().all(Json::is_string) => {
                        settings.values = Some(values.clone());
                    }
                    _ => self.report.drop(&path, "values is no record of texts")?,
                },
                _ => {
                    debug_assert!(!TOP_KEYS.contains(&key.as_str()));
                    self.report.drop(&path, format!("unknown key {key}"))?;
                }
            }
        }
        Ok(settings)
    }

    /// A section: its settings as attributes, its blocks, then its footnotes' text
    /// (DOCE-FORMAT-1.2, 1.6).
    fn section(&mut self, section: &Json, path: &Path) -> Result<Option<BlockTree>, FormatError> {
        let Json::Object(map) = section else {
            self.report.drop(path, "a section is no record")?;
            return Ok(None);
        };
        let kind = self.block_kind(SECTION);
        let mut attrs = Attrs::new();
        for (key, value) in map {
            let path = path.key(key);
            let fits = match key.as_str() {
                "id" | "name" => value.is_string() || value.is_null(),
                "editable" => value.is_boolean(),
                "header" | "footer" => value.is_object(),
                "content" => true,
                _ => {
                    debug_assert!(!SECTION_KEYS.contains(&key.as_str()));
                    self.report.drop(&path, format!("unknown key {key}"))?;
                    continue;
                }
            };
            if !fits {
                self.report
                    .drop(&path, format!("{key} is of the wrong kind"))?;
            } else if key != "content" {
                attrs.set(key, crate::value::from_json(value));
            }
        }
        let mut footnotes = Vec::new();
        let mut children = match map.get("content") {
            Some(Json::Array(content)) => {
                self.blocks(content, kind, &path.key("content"), &mut footnotes)?
            }
            Some(_) => {
                self.report
                    .drop(&path.key("content"), "content is no list")?;
                Vec::new()
            }
            None => Vec::new(),
        };
        if children.is_empty() {
            // An empty section reads with one empty paragraph, and writes back empty.
            let paragraph = self.block_kind("paragraph");
            children.push(BlockTree::text(self.id()?, paragraph, InlineText::new()));
        }
        if !footnotes.is_empty() {
            let text_kind = self.block_kind(FOOTNOTE_TEXT);
            let mut texts = Vec::with_capacity(footnotes.len());
            for footnote in footnotes {
                texts.push(
                    BlockTree::text(self.id()?, text_kind, footnote.text)
                        .with_attrs(Attrs::new().with("id", footnote.id)),
                );
            }
            let footnotes_kind = self.block_kind(FOOTNOTES);
            children.push(BlockTree::container(self.id()?, footnotes_kind, texts));
        }
        Ok(Some(
            BlockTree::container(self.id()?, kind, children).with_attrs(attrs),
        ))
    }

    fn blocks(
        &mut self,
        content: &[Json],
        parent: BlockTypeId,
        path: &Path,
        footnotes: &mut Vec<FootnoteText>,
    ) -> Result<Vec<BlockTree>, FormatError> {
        let mut trees = Vec::with_capacity(content.len());
        for (index, node) in content.iter().enumerate() {
            if let Some(tree) = self.block(node, parent, &path.index(index), footnotes)? {
                trees.push(tree);
            }
        }
        Ok(trees)
    }

    /// One block, or `None` when it is left out.
    fn block(
        &mut self,
        node: &Json,
        parent: BlockTypeId,
        path: &Path,
        footnotes: &mut Vec<FootnoteText>,
    ) -> Result<Option<BlockTree>, FormatError> {
        let Some((name, map)) = node_type(node) else {
            self.report
                .drop(path, "a node is no record naming its type")?;
            return Ok(None);
        };
        let Some(kind) = self
            .schema
            .block(name)
            .filter(|_| self.contract.node(name).is_some())
        else {
            let message = match shape_of(name) {
                Some(Shape::Embed) => format!("{name} cannot stand among blocks"),
                _ => format!("unknown node {name}"),
            };
            return self.unreadable_block(node, path, message);
        };
        let parent_name = self.schema.block_name(parent).to_owned();
        if name == CAPTION || !self.schema.schema().allows_child(Some(parent), kind) {
            return self.unreadable_block(
                node,
                path,
                format!("{name} cannot stand in {parent_name}"),
            );
        }
        let Some(attrs) = self.node_attrs(name, map, path)? else {
            return Ok(None);
        };
        let id = self.id()?;
        let tree = match shape_of(name) {
            Some(Shape::Text) => {
                let text = self.inline(map.get("content"), path, footnotes, false)?;
                BlockTree::text(id, kind, text)
            }
            Some(Shape::Leaf) => {
                if map.contains_key("content") {
                    self.report
                        .drop(&path.key("content"), format!("{name} holds no content"))?;
                }
                BlockTree::leaf(id, kind)
            }
            Some(Shape::Container(_)) => {
                let content = match map.get("content") {
                    Some(Json::Array(content)) => content.as_slice(),
                    Some(_) => {
                        self.report
                            .drop(&path.key("content"), "content is no list")?;
                        &[]
                    }
                    None => &[],
                };
                let children = if CAPTIONED.contains(&name) {
                    self.captioned(name, content, kind, &path.key("content"), footnotes)?
                } else {
                    self.blocks(content, kind, &path.key("content"), footnotes)?
                };
                BlockTree::container(id, kind, children)
            }
            Some(Shape::Embed) | None => unreachable!("blocks have a block shape"),
        };
        Ok(Some(tree.with_attrs(attrs)))
    }

    /// The children of a table, a figure or a code block: the stored caption first (an empty
    /// one when none is stored), then the rest (DOCE-FORMAT-1.1).
    fn captioned(
        &mut self,
        name: &str,
        content: &[Json],
        kind: BlockTypeId,
        path: &Path,
        footnotes: &mut Vec<FootnoteText>,
    ) -> Result<Vec<BlockTree>, FormatError> {
        let caption_kind = self.block_kind(CAPTION);
        let stored_caption = content
            .first()
            .and_then(node_type)
            .filter(|(first, _)| *first == CAPTION);
        let caption = match stored_caption {
            Some((_, map)) => {
                let path = path.index(0);
                let attrs = self.node_attrs(CAPTION, map, &path)?.unwrap_or_default();
                let text = self.inline(map.get("content"), &path, footnotes, false)?;
                BlockTree::text(self.id()?, caption_kind, text).with_attrs(attrs)
            }
            None => BlockTree::text(self.id()?, caption_kind, InlineText::new()),
        };
        let first_after = usize::from(stored_caption.is_some());
        let rest = &content[first_after..];
        let mut children = vec![caption];
        if name == "codeBlock" {
            let mut code = InlineText::new();
            for (offset, node) in rest.iter().enumerate() {
                let path = path.index(first_after + offset);
                match node_type(node) {
                    Some(("text", map)) => {
                        if let Some(text) = self.text(map, &path)? {
                            code.append(text);
                        }
                    }
                    _ => self.report.drop(&path, "a code block holds text only")?,
                }
            }
            let code_kind = self.block_kind(CODE_TEXT);
            children.push(BlockTree::text(self.id()?, code_kind, code));
        } else {
            for (offset, node) in rest.iter().enumerate() {
                let path = path.index(first_after + offset);
                if let Some(tree) = self.block(node, kind, &path, footnotes)? {
                    children.push(tree);
                }
            }
        }
        Ok(children)
    }

    /// Inline content: text and embeds. A footnote's text goes to `footnotes`; `in_footnote`
    /// says the content is a footnote's own text, where no footnote may stand
    /// (DOCE-FORMAT-1.9).
    fn inline(
        &mut self,
        content: Option<&Json>,
        path: &Path,
        footnotes: &mut Vec<FootnoteText>,
        in_footnote: bool,
    ) -> Result<InlineText, FormatError> {
        let mut text = InlineText::new();
        let Some(content) = content else {
            return Ok(text);
        };
        let path = path.key("content");
        let Json::Array(content) = content else {
            self.report.drop(&path, "content is no list")?;
            return Ok(text);
        };
        for (index, node) in content.iter().enumerate() {
            let path = path.index(index);
            let Some((name, map)) = node_type(node) else {
                self.report
                    .drop(&path, "a node is no record naming its type")?;
                continue;
            };
            if name == "text" {
                if let Some(run) = self.text(map, &path)? {
                    text.append(run);
                }
                continue;
            }
            let embed_kind = self.schema.embed(name);
            let Some(kind) = embed_kind.filter(|_| self.contract.node(name).is_some()) else {
                let message = if shape_of(name).is_some() {
                    format!("{name} cannot stand in text")
                } else {
                    format!("unknown node {name}")
                };
                if let Some(kept) = self.unreadable_inline(node, &path, message)? {
                    text.append(kept);
                }
                continue;
            };
            if in_footnote && name == FOOTNOTE {
                let message = "a footnote cannot stand in a footnote";
                if let Some(kept) = self.unreadable_inline(node, &path, message)? {
                    text.append(kept);
                }
                continue;
            }
            let Some(mut attrs) = self.node_attrs(name, map, &path)? else {
                continue;
            };
            let marks = read_marks(map.get("marks"), &path, &mut self.report)?;
            if name == FOOTNOTE {
                let id = self.footnote_id(attrs.get("id").and_then(Value::as_str));
                attrs.set("id", id.clone());
                let mut inner = Vec::new();
                let footnote_text = self.inline(map.get("content"), &path, &mut inner, true)?;
                footnotes.push(FootnoteText {
                    id,
                    text: footnote_text,
                });
            } else if map.contains_key("content") {
                self.report
                    .drop(&path.key("content"), format!("{name} holds no content"))?;
            }
            text.append(InlineText::embed(Embed { kind, attrs }, marks));
        }
        Ok(text)
    }

    /// A stored text node, or `None` when it is left out.
    fn text(
        &mut self,
        map: &Map<String, Json>,
        path: &Path,
    ) -> Result<Option<InlineText>, FormatError> {
        let Some(Json::String(text)) = map.get("text") else {
            self.report.drop(path, "a text node holds no text")?;
            return Ok(None);
        };
        self.unknown_keys(map, path)?;
        let marks = read_marks(map.get("marks"), path, &mut self.report)?;
        Ok(Some(InlineText::plain(text, marks)))
    }

    /// A node's attributes, or `None` when the node is left out for lacking a required one.
    fn node_attrs(
        &mut self,
        name: &str,
        map: &Map<String, Json>,
        path: &Path,
    ) -> Result<Option<Attrs>, FormatError> {
        self.unknown_keys(map, path)?;
        let spec = self
            .contract
            .node(name)
            .map(|node| node.attrs.as_slice())
            .unwrap_or_default();
        if map.contains_key("marks") && shape_of(name) != Some(Shape::Embed) {
            self.report
                .drop(&path.key("marks"), format!("{name} carries no marks"))?;
        }
        let attrs = read_attrs(spec, map.get("attrs"), name, path, &mut self.report)?;
        if let Some(missing) = missing_required(spec, &attrs) {
            self.report.drop(path, format!("{name} has no {missing}"))?;
            return Ok(None);
        }
        Ok(Some(attrs))
    }

    fn unknown_keys(&mut self, map: &Map<String, Json>, path: &Path) -> Result<(), FormatError> {
        for key in map.keys().filter(|key| !NODE_KEYS.contains(&key.as_str())) {
            self.report
                .drop(&path.key(key), format!("unknown key {key}"))?;
        }
        Ok(())
    }

    /// A block the schema does not know, or that cannot stand where it is: kept whole under
    /// [`Unknown::Keep`] when it has a stored node's shape, left out otherwise.
    fn unreadable_block(
        &mut self,
        node: &Json,
        path: &Path,
        message: String,
    ) -> Result<Option<BlockTree>, FormatError> {
        if self.keeps(node) {
            self.report.keep(path, message);
            let kind = self.block_kind(KEPT_BLOCK);
            let attrs = Attrs::new().with(KEPT_NODE, node.to_string());
            return Ok(Some(BlockTree::leaf(self.id()?, kind).with_attrs(attrs)));
        }
        self.report.drop(path, message)?;
        Ok(None)
    }

    /// The inline counterpart of [`Reader::unreadable_block`].
    fn unreadable_inline(
        &mut self,
        node: &Json,
        path: &Path,
        message: impl Into<String>,
    ) -> Result<Option<InlineText>, FormatError> {
        if self.keeps(node) {
            self.report.keep(path, message);
            let kind = self
                .schema
                .embed(KEPT_INLINE)
                .expect("the schema keeps inline nodes");
            let attrs = Attrs::new().with(KEPT_NODE, node.to_string());
            return Ok(Some(InlineText::embed(
                Embed { kind, attrs },
                MarkSet::empty(),
            )));
        }
        self.report.drop(path, message)?;
        Ok(None)
    }

    fn keeps(&self, node: &Json) -> bool {
        self.report.policy == Unknown::Keep && is_stored_node(node)
    }

    /// A footnote's id: its stored one, unless it has none or an earlier footnote holds it;
    /// then the first free id of the element id form, counting up from `00000001`.
    fn footnote_id(&mut self, stored: Option<&str>) -> String {
        if let Some(stored) = stored.filter(|id| !self.footnote_ids.contains(*id)) {
            self.footnote_ids.insert(stored.to_owned());
            return stored.to_owned();
        }
        // Fewer ids are taken than there are 8-digit ids, so one of the first `taken + 1` is free.
        let taken = self.stored_footnote_ids.len() + self.footnote_ids.len();
        let free = (1..=u32::try_from(taken + 1).unwrap_or(u32::MAX))
            .map(|number| format!("{number:08x}"))
            .find(|id| !self.stored_footnote_ids.contains(id) && !self.footnote_ids.contains(id))
            .expect("one of the first taken + 1 ids is free");
        self.footnote_ids.insert(free.clone());
        free
    }

    fn block_kind(&self, name: &str) -> BlockTypeId {
        self.schema
            .block(name)
            .expect("the document schema holds its own block types")
    }
}

fn node_type(node: &Json) -> Option<(&str, &Map<String, Json>)> {
    let map = node.as_object()?;
    Some((map.get("type")?.as_str()?, map))
}

/// Whether `node` has a stored node's shape all the way down: a record naming its type, with
/// attributes that are a record and content and marks that are lists (DOCE-FORMAT-1.5).
fn is_stored_node(node: &Json) -> bool {
    let Some((_, map)) = node_type(node) else {
        return false;
    };
    map.get("attrs").is_none_or(Json::is_object)
        && map.get("marks").is_none_or(|marks| {
            marks
                .as_array()
                .is_some_and(|marks| marks.iter().all(Json::is_object))
        })
        && map.get("content").is_none_or(|content| {
            content
                .as_array()
                .is_some_and(|content| content.iter().all(is_stored_node))
        })
}

/// Every footnote id stored anywhere in `json`.
fn collect_footnote_ids(json: &Json, ids: &mut HashSet<String>) {
    match json {
        Json::Object(map) => {
            if map.get("type").and_then(Json::as_str) == Some(FOOTNOTE)
                && let Some(id) = map
                    .get("attrs")
                    .and_then(|attrs| attrs.get("id"))
                    .and_then(Json::as_str)
            {
                ids.insert(id.to_owned());
            }
            for value in map.values() {
                collect_footnote_ids(value, ids);
            }
        }
        Json::Array(items) => {
            for item in items {
                collect_footnote_ids(item, ids);
            }
        }
        _ => {}
    }
}
