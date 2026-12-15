# Stored Formats

docrust-editor reads and writes document-editor's stored document format (`formatVersion` 1)
unchanged, so a file written by either library reads in the other.

## DRE-FORMAT-1 - Documents

### DRE-FORMAT-1.1 - Reading and writing back

`read_document_file(value, policy)` shall read a parsed stored document into a `StoredDocument`
(its settings and its canvist document) and `write_document_file` shall write it back. Every
regression document of document-editor (`tests/fixtures/documents`) shall read under the strict
policy and write back to the same JSON, with its keys in the same order: `type`, `attrs`,
`content`, `text`, `marks` in a node; attributes in the contract's order, each at its default
left out; marks in schema order. A table, a figure and a code block stored without a caption
shall read with an empty one, which is written back.

Ports: DOCE-FORMAT-1.1, DOCE-FORMAT-1.3
Implementation: `crates/model/src/read.rs`, `crates/model/src/write.rs`, `crates/model/src/attrs.rs`
Verification: `crates/model/tests/format.rs`

### DRE-FORMAT-1.2 - Read for the editor

A footnote stored without an `id`, or with one an earlier footnote holds, shall read with the
first id of the element id form no stored footnote holds, counting up from `00000001`, and be
written back with it. Overlapping marks of one type shall read in canonical order
(DRE-SCHEMA-1.4), whatever order they are stored in.

Ports: DOCE-FORMAT-1.2
Implementation: `crates/model/src/read.rs`, `crates/model/src/marks.rs`
Verification: `crates/model/tests/format.rs`

### DRE-FORMAT-1.3 - Attribute values

A whole number shall read as an integer and any other number as a float, so it writes back as
the same JSON. canvist keeps a record's keys sorted, so a record inside an attribute value or a
section's header or footer is written with its keys sorted; its content is unchanged.

Ports: DOCE-FORMAT-1.1
Implementation: `crates/model/src/value.rs`
Verification: `crates/model/tests/format.rs`

### DRE-FORMAT-1.4 - Unreadable documents

Under the default policy (`Unknown::Throw`), a node, mark or attribute the schema does not know,
a node its parent does not allow, a node key, top-level key or section key the format does not
know, a setting of the wrong kind or a part of the wrong shape shall refuse the document with a
`FormatError` whose `path` names the first problem, such as `sections[0].content[1]`. A value
that is no record, holds another `formatVersion`, holds no list of `sections` or no section that
can be read shall be refused under every policy.

Ports: DOCE-FORMAT-1.4
Implementation: `crates/model/src/read.rs`, `crates/model/src/problems.rs`
Verification: `crates/model/tests/format.rs`

### DRE-FORMAT-1.5 - Lenient reading

Under `Unknown::Drop`, what cannot be read shall be left out and listed in `problems` with its
path and `kept: false`: a node with its content, a mark, an attribute, a key, a setting. Under
`Unknown::Keep` the same, except that a node the schema does not know, or one that cannot stand
where it is, shall be kept whole as a `keptBlock` or `keptInline` placeholder holding its stored
JSON, listed with `kept: true`, and written back exactly as it was stored; a node without a stored
node's shape is left out under `Keep` too.

Ports: DOCE-FORMAT-1.5
Implementation: `crates/model/src/read.rs`, `crates/model/src/write.rs`
Verification: `crates/model/tests/format.rs`

### DRE-FORMAT-1.6 - Settings

A document's `template`, `language`, `direction` and `values`, and a section's `id`, `name`,
`editable`, `header` and `footer`, shall be read and written back, each left out when unset. An
empty section shall read with one empty paragraph and be written back empty.

Ports: DOCE-FORMAT-1.6, DOCE-FORMAT-1.7
Implementation: `crates/model/src/read.rs`, `crates/model/src/write.rs`, `crates/model/src/document.rs`
Verification: `crates/model/tests/format.rs`

## Not ported yet

DOCE-FORMAT-1.8 (value rules), 1.9 (body-only content), 1.10 (column widths), the language tag
check of 1.7, DOCE-FORMAT-2 and 3 (templates and inheritance), 4 (Markdown), 5 (Word), 6 (HTML),
7.2 and 7.3 (golden files, registries), 8 (versions), 9 (stored-file readers).
