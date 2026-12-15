//! The stored schema contract: document-editor's node and mark types, their stored names and
//! their attributes in order with their defaults (DRE-SCHEMA-1.2).
//!
//! `contract/stored-schema.json` is generated from document-editor by `tools/sync-schema.mjs`;
//! never edit it by hand. Everything the format writes in a fixed order (attributes, marks)
//! follows it.

use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value as Json;

/// One attribute of a node or mark type.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttrContract {
    /// The editor's name for it.
    pub name: String,
    /// The name it is stored under; `None` for an attribute the format never stores, such as a
    /// split part's index.
    pub stored: Option<String>,
    /// Whether it has a default; one without must be given.
    pub has_default: bool,
    /// The default, left out when stored (DOCE-FORMAT-1.1).
    pub default: Json,
}

/// One node type.
#[derive(Clone, Debug, Deserialize)]
pub struct NodeContract {
    /// The editor's name, such as `table_cell`.
    pub name: String,
    /// The stored name, such as `tableCell`; `None` for a type the format does not store.
    pub stored: Option<String>,
    /// Whether it sits in text.
    pub inline: bool,
    /// Whether it has no content.
    pub leaf: bool,
    /// Its content expression in the editor's schema.
    pub content: String,
    /// The groups it is in.
    pub group: String,
    /// Its attributes, in the order they are stored.
    pub attrs: Vec<AttrContract>,
}

/// One mark type.
#[derive(Clone, Debug, Deserialize)]
pub struct MarkContract {
    /// The editor's name, such as `comment_highlight`.
    pub name: String,
    /// The stored name, such as `comment`.
    pub stored: Option<String>,
    /// Whether a run can carry several marks of this type, as comment anchors and suggestions
    /// do (DOCE-SCHEMA-5.1).
    pub overlapping: bool,
    /// Whether typing at its end extends it.
    pub inclusive: bool,
    /// Its attributes, in the order they are stored.
    pub attrs: Vec<AttrContract>,
}

/// The whole contract: node types and mark types, each in schema order.
#[derive(Clone, Debug, Deserialize)]
pub struct Contract {
    /// Node types in schema order.
    pub nodes: Vec<NodeContract>,
    /// Mark types in schema order, which is the order a run's marks are stored in.
    pub marks: Vec<MarkContract>,
}

impl Contract {
    /// The contract generated from document-editor.
    ///
    /// # Panics
    /// Never: the embedded file is checked by this crate's tests.
    pub fn get() -> &'static Self {
        static CONTRACT: OnceLock<Contract> = OnceLock::new();
        CONTRACT.get_or_init(|| {
            serde_json::from_str(include_str!("../contract/stored-schema.json"))
                .expect("contract/stored-schema.json is a stored schema contract")
        })
    }

    /// The node type stored under `stored`.
    pub fn node(&self, stored: &str) -> Option<&NodeContract> {
        self.nodes
            .iter()
            .find(|node| node.stored.as_deref() == Some(stored))
    }

    /// The node type the editor names `name`.
    pub fn node_named(&self, name: &str) -> Option<&NodeContract> {
        self.nodes.iter().find(|node| node.name == name)
    }

    /// The mark type stored under `stored`.
    pub fn mark(&self, stored: &str) -> Option<&MarkContract> {
        self.marks
            .iter()
            .find(|mark| mark.stored.as_deref() == Some(stored))
    }
}

impl NodeContract {
    /// The attribute stored under `stored`.
    pub fn attr(&self, stored: &str) -> Option<&AttrContract> {
        stored_attr(&self.attrs, stored)
    }

    /// The attributes the format stores, in order.
    pub fn stored_attrs(&self) -> impl Iterator<Item = &AttrContract> {
        self.attrs.iter().filter(|attr| attr.stored.is_some())
    }
}

impl MarkContract {
    /// The attribute stored under `stored`.
    pub fn attr(&self, stored: &str) -> Option<&AttrContract> {
        stored_attr(&self.attrs, stored)
    }
}

fn stored_attr<'a>(attrs: &'a [AttrContract], stored: &str) -> Option<&'a AttrContract> {
    attrs
        .iter()
        .find(|attr| attr.stored.as_deref() == Some(stored))
}
