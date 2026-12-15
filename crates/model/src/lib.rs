//! # `docrust-model`
//!
//! The document model of docrust-editor, the Rust port of document-editor: its schema on
//! canvist and the stored document format, which stays the one document-editor reads and
//! writes (`formatVersion` 1), so a file written by either library reads in the other.
//!
//! - [`DocumentSchema`] builds the canvist schema from the stored schema contract generated
//!   from document-editor (`contract/stored-schema.json`), so names, attributes, their order
//!   and their defaults cannot drift from the format (specs/SCHEMA.md).
//! - [`read_document_file`] reads a stored document into a [`StoredDocument`], strictly or
//!   leniently ([`Unknown`]), and [`write_document_file`] writes it back unchanged
//!   (specs/FORMAT.md).
//!
//! ```
//! use docrust_model::{Unknown, read_document_file, write_document_file};
//!
//! let stored = serde_json::json!({
//!     "formatVersion": 1,
//!     "template": { "id": "report" },
//!     "sections": [{ "content": [
//!         { "type": "paragraph", "content": [{ "type": "text", "text": "Hello" }] }
//!     ] }]
//! });
//! let read = read_document_file(&stored, Unknown::Throw)?;
//! assert_eq!(read.document.doc.plain_text(), "Hello");
//! assert_eq!(write_document_file(&read.document), stored);
//! # Ok::<(), docrust_model::FormatError>(())
//! ```

mod attrs;
pub mod contract;
mod document;
mod marks;
mod problems;
mod read;
pub mod schema;
mod value;
mod write;

pub use document::{DocumentSettings, StoredDocument};
pub use problems::{FormatError, Problem, Unknown};
pub use read::{FORMAT_VERSION, ReadDocument, read_document_file};
pub use schema::DocumentSchema;
pub use write::write_document_file;

/// The canvist version this crate is built and tested against.
pub use canvist;
