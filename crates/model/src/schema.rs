//! The document schema on canvist (DRE-SCHEMA-1).
//!
//! Each stored node type becomes a canvist block or inline embed named by its stored name, and
//! each stored mark type a canvist mark, in the contract's order. The editor's page structure is
//! not part of the document: a section holds its blocks directly, then the text of its
//! footnotes (DRE-SCHEMA-1.3).

use std::sync::{Arc, OnceLock};

use canvist::model::{
    Attrs, BlockSpec, BlockTypeId, EmbedSpec, EmbedTypeId, MarkSpec, MarkTypeId, Schema,
};

use crate::contract::Contract;

/// A section of the document: its blocks, then its `footnotes`.
pub const SECTION: &str = "section";
/// A section's footnote texts, its last child when it has footnotes.
pub const FOOTNOTES: &str = "footnotes";
/// The text of one footnote, paired with its marker by the footnote id.
pub const FOOTNOTE_TEXT: &str = "footnoteText";
/// The text of a code block, after its caption.
pub const CODE_TEXT: &str = "code";
/// A caption: the first child of a table, a figure and a code block.
pub const CAPTION: &str = "caption";
/// A block kept whole under the `keep` reading policy (DOCE-FORMAT-1.5).
pub const KEPT_BLOCK: &str = "keptBlock";
/// An inline node kept whole under the `keep` reading policy.
pub const KEPT_INLINE: &str = "keptInline";
/// The inline embed that marks where a footnote is cited.
pub const FOOTNOTE: &str = "footnote";
/// The attribute of a self-overlapping mark that lists each of its marks (DRE-SCHEMA-1.4).
pub const INSTANCES: &str = "instances";
/// The attribute holding a kept node, as compact JSON.
pub const KEPT_NODE: &str = "stored";

/// How a stored node type is held in canvist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A block holding text with marks and embeds.
    Text,
    /// A block holding child blocks of these types or groups, in this order where the format
    /// fixes one (a caption first).
    Container(&'static [&'static str]),
    /// A block with no content.
    Leaf,
    /// An inline embed.
    Embed,
}

/// Every stored node type but text, how canvist holds it and the groups it is in. The editor's
/// own holders (`table_figure`, `code_figure`) are folded into the table and the code block.
pub const STRUCTURE: &[(&str, Shape, &[&str])] = &[
    ("paragraph", Shape::Text, &["block"]),
    ("heading", Shape::Text, &["block"]),
    ("blockquote", Shape::Container(&["block"]), &["block"]),
    ("pageBreak", Shape::Leaf, &["block"]),
    ("contents", Shape::Leaf, &["block"]),
    ("rule", Shape::Leaf, &["block"]),
    (
        "codeBlock",
        Shape::Container(&[CAPTION, CODE_TEXT]),
        &["block"],
    ),
    ("figure", Shape::Container(&[CAPTION]), &["block"]),
    (
        "table",
        Shape::Container(&[CAPTION, "tableRow"]),
        &["block"],
    ),
    ("caption", Shape::Text, &["caption"]),
    ("orderedList", Shape::Container(&["listItem"]), &["block"]),
    ("bulletList", Shape::Container(&["listItem"]), &["block"]),
    ("listItem", Shape::Container(&["block"]), &["list_item"]),
    (
        "tableRow",
        Shape::Container(&["tableCell", "tableHeader"]),
        &["table_row"],
    ),
    ("tableCell", Shape::Container(&["block"]), &["cell"]),
    ("tableHeader", Shape::Container(&["block"]), &["cell"]),
    ("linkedCode", Shape::Leaf, &["block"]),
    ("mathBlock", Shape::Leaf, &["block"]),
    ("columns", Shape::Container(&["column"]), &["layout"]),
    ("column", Shape::Container(&["block"]), &["column"]),
    ("script", Shape::Container(&["block"]), &["block"]),
    ("templateBlock", Shape::Container(&["block"]), &["block"]),
    ("embed", Shape::Container(&["block"]), &["block"]),
    ("variable", Shape::Embed, &[]),
    ("mention", Shape::Embed, &[]),
    ("footnote", Shape::Embed, &[]),
    ("image", Shape::Embed, &[]),
    ("lineBreak", Shape::Embed, &[]),
    ("math", Shape::Embed, &[]),
    ("signature", Shape::Embed, &[]),
    ("abbreviation", Shape::Embed, &[]),
    ("embed_inline", Shape::Embed, &[]),
];

/// The block types the port adds for its own structure.
const OWN_BLOCKS: &[(&str, Shape, &[&str])] = &[
    (
        SECTION,
        Shape::Container(&["block", "layout", FOOTNOTES]),
        &["section"],
    ),
    (
        FOOTNOTES,
        Shape::Container(&[FOOTNOTE_TEXT]),
        &["footnotes"],
    ),
    (FOOTNOTE_TEXT, Shape::Text, &["footnote_text"]),
    (CODE_TEXT, Shape::Text, &["code_text"]),
    (KEPT_BLOCK, Shape::Leaf, &["block"]),
];

/// The schema of a document, with its types looked up by stored name.
#[derive(Debug)]
pub struct DocumentSchema {
    schema: Arc<Schema>,
}

impl DocumentSchema {
    /// The document schema, built once from the contract.
    ///
    /// # Panics
    /// Never: the structure table and the contract are checked by this crate's tests.
    pub fn get() -> &'static Self {
        static SCHEMA: OnceLock<DocumentSchema> = OnceLock::new();
        SCHEMA.get_or_init(|| Self {
            schema: Arc::new(build().expect("the document schema builds")),
        })
    }

    /// The canvist schema.
    pub fn schema(&self) -> &Arc<Schema> {
        &self.schema
    }

    /// The block type stored as `name`, or one of the port's own (`section`, `footnotes`...).
    pub fn block(&self, name: &str) -> Option<BlockTypeId> {
        self.schema.block_type(name)
    }

    /// The inline embed type stored as `name`.
    pub fn embed(&self, name: &str) -> Option<EmbedTypeId> {
        self.schema.embed_type(name)
    }

    /// The mark type stored as `name`.
    pub fn mark(&self, name: &str) -> Option<MarkTypeId> {
        self.schema.mark_type(name)
    }

    /// The name of block type `kind`.
    pub fn block_name(&self, kind: BlockTypeId) -> &str {
        &self.schema.block(kind).name
    }

    /// The name of embed type `kind`.
    pub fn embed_name(&self, kind: EmbedTypeId) -> &str {
        &self.schema.embed(kind).name
    }

    /// The name of mark type `kind`.
    pub fn mark_name(&self, kind: MarkTypeId) -> &str {
        &self.schema.mark(kind).name
    }
}

/// How the stored node type `name` is held, if the schema knows it.
pub fn shape_of(name: &str) -> Option<Shape> {
    STRUCTURE
        .iter()
        .chain(OWN_BLOCKS)
        .find(|(entry, ..)| *entry == name)
        .map(|(_, shape, _)| *shape)
}

/// Builds the canvist schema: the port's own blocks, every stored type of the contract in
/// [`STRUCTURE`], and every stored mark in the contract's order, which is the order a run's
/// marks are stored in (DRE-SCHEMA-1.4).
fn build() -> Result<Schema, canvist::model::SchemaError> {
    let contract = Contract::get();
    let mut builder = Schema::builder();
    for (name, shape, groups) in OWN_BLOCKS.iter().chain(STRUCTURE) {
        let spec = match shape {
            Shape::Text => BlockSpec::text(name),
            Shape::Container(children) => BlockSpec::container(name, children),
            Shape::Leaf => BlockSpec::leaf(name),
            Shape::Embed => {
                builder = builder.embed(EmbedSpec::new(name));
                continue;
            }
        };
        builder = builder.block(spec.groups(groups).attrs(Attrs::new()));
    }
    builder = builder.embed(EmbedSpec::new(KEPT_INLINE));
    for mark in &contract.marks {
        let Some(stored) = mark.stored.as_deref() else {
            continue;
        };
        builder = builder.mark(MarkSpec::new(stored).inclusive(mark.inclusive));
    }
    // A document holds sections. canvist takes its default text block from the root's children,
    // so the root admits a paragraph too; the reader never puts one there.
    builder.root(&[SECTION, "paragraph"]).build()
}
