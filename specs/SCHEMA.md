# Document Schema

The document is a canvist document whose schema is built from document-editor's stored schema
contract, so a stored document means the same in both libraries.

## DRE-SCHEMA-1 - Assembly

### DRE-SCHEMA-1.1 - One schema

`DocumentSchema::get()` shall build one canvist schema: the root holds sections; a section holds
blocks and column layouts, then, when it has footnotes, one `footnotes` block; a table, a figure
and a code block hold their `caption` first; a list holds list items, a row holds cells and a
column layout holds columns. A block type is named by its stored name, so a block's type is the
`type` it is stored under. canvist takes the default text block from the root's children, so the
root admits a paragraph too; reading never puts one there.

Ports: DOCE-SCHEMA-1.1
Implementation: `crates/model/src/schema.rs`
Verification: `crates/model/tests/schema.rs`

### DRE-SCHEMA-1.2 - The stored schema contract

`crates/model/contract/stored-schema.json` shall list document-editor's node and mark types in
schema order, each with its stored name, whether it sits in text, and its attributes in the order
they are stored with their defaults. `tools/sync-schema.mjs` generates it from a document-editor
checkout; it is never edited by hand. Every stored type shall have a shape in the port
(`STRUCTURE`: text block, container, leaf or inline embed) and every shape a stored type, so a
type added to document-editor fails the tests until the port holds it.

Ports: DOCE-FORMAT-7.1
Implementation: `crates/model/src/contract.rs`, `crates/model/src/schema.rs`, `tools/sync-schema.mjs`, `tools/stored-schema.dump.test.ts`
Verification: `crates/model/tests/schema.rs`

### DRE-SCHEMA-1.3 - Sections and footnotes

The editor's pages are not part of the document: a section holds its blocks directly. A
footnote's marker shall be a `footnote` embed where it is cited, carrying its attributes, and its
text a `footnoteText` block in the section's `footnotes` block, with the footnote's `id`, in the
order the markers stand. A code block's text shall be a `code` text block after its caption.

Ports: DOCE-SCHEMA-3.1, DOCE-FORMAT-1.2
Implementation: `crates/model/src/schema.rs`, `crates/model/src/read.rs`
Verification: `crates/model/tests/format.rs`

### DRE-SCHEMA-1.4 - Marks

The schema shall hold every stored mark type in the contract's order, which is the order a run's
marks are stored in. canvist keeps one mark of a type on a run; a type that does not exclude
itself (comment anchors, suggested insertions, deletions and format changes) shall be held as one
mark whose `instances` list each stored mark, in canonical order: by `id`, then `thread`, then the
rest of their attributes as JSON.

Ports: DOCE-SCHEMA-5.1
Implementation: `crates/model/src/schema.rs`, `crates/model/src/marks.rs`
Verification: `crates/model/tests/schema.rs`, `crates/model/tests/format.rs`

## Not ported yet

DOCE-SCHEMA-1.2 to 1.4 (host types, refinements and presentation), DOCE-SCHEMA-2 (element
attributes as editing behaviour: they are read and written, not yet acted on), DOCE-SCHEMA-3
(HTML markup), DOCE-SCHEMA-4 (references), DOCE-SCHEMA-6 (sections and regions as structure).
