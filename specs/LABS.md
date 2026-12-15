# Labs

## DRE-LABS-1 - Reader lab

### DRE-LABS-1.1 - Reading each regression document

The reader lab shall read the regression document picked in its bar under the strict policy,
draw it read-only (a sheet per section, footnotes numbered per section and listed at its end,
comments, suggestions and other marks shown on the text), show the stored JSON the writer writes
back, and say in its status bar whether that JSON equals the stored one. It runs natively
(`cargo run -p docrust-labs`) and on the web (`tools/build-web.sh`, `?doc=<name>&view=stored&
theme=dark&flavor=shadcn`), with the rusty-components theme in either stylesheet. The drawing is
a stand-in until the paged view: no pagination, and merged rows are not drawn merged.

Implementation: `labs/src/app.rs`, `labs/src/preview.rs`, `labs/src/lib.rs`
Verification: `labs/tests/reader.rs`

### DRE-LABS-1.2 - The documents

The lab shall hold every regression document in `tests/fixtures/documents`, by file name.

Implementation: `labs/src/fixtures.rs`
Verification: `labs/tests/reader.rs`
