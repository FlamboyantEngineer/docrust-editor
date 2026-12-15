//! A stored document held for the editor: its own settings beside its canvist document.

use canvist::model::Document;
use serde_json::{Map, Value as Json};

/// A document's own settings, kept beside its sections (DOCE-FORMAT-1.1, 1.7). Each is `None`
/// when unset, and is then left out when written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentSettings {
    /// The template it uses, pinned at a revision: `{ id, revision? }`, kept as stored.
    pub template: Option<Map<String, Json>>,
    /// The language its text is laid out in, a language tag.
    pub language: Option<String>,
    /// The direction its text runs in, `ltr` or `rtl`.
    pub direction: Option<String>,
    /// The text each variable it shows had when last refreshed, by key.
    pub values: Option<Map<String, Json>>,
}

/// A document read from the stored format.
#[derive(Debug)]
pub struct StoredDocument {
    /// The document's own settings.
    pub settings: DocumentSettings,
    /// The canvist document: one `section` block per stored section (DRE-SCHEMA-1.3).
    pub doc: Document,
}
